//! 자동 저장·복구 코어 — Sprint 7 `S7-4a` / ADR-S7 §2.5 (`D9=A`).
//!
//! # 역할 경계
//!
//! - **판정**: [`AutosavePolicy::should_snapshot()`] 은 시간을 **인자로 주입**받는 순수 함수다.
//!   Why: Slint 타이머·GUI 없이 "2초 idle + 5초 최소 간격" 불변식을 단위 테스트로 고정한다.
//! - **스케줄**: [`AutosaveSchedule`] 은 "편집 시각·스냅샷 시각"만 보관하고 **다음 tick 까지의
//!   대기 시간**([`AutosaveSchedule::next_delay_ms()`])을 판정한다. 타이머는 이것을 소비하는
//!   핸들러(`EditorHandlers::run_autosave_tick`)가 소유한다 — 이 모듈은 여전히 UI 를 모른다.
//! - **I/O**: [`AutosaveStore`] 는 스냅샷 본문(`session.pgml`)·메타(`session.json`)의
//!   쓰기·읽기·삭제만 담당한다. 시작 시퀀스·복구 프롬프트·삭제 트리거는 `S7-4b`,
//!   디바운스 연동 스케줄(`S7-4c`)은 아래 [`AutosaveSchedule`] + 핸들러 배선이 담당한다.
//! - **경로**: 조립은 [`PgmlPaths`] 에 위임한다(ADR-S7 §2.3 — 경로 문자열 재조립 금지).
//!
//! # 메타 파일의 지위
//!
//! 스냅샷 **본문이 정본**이고 메타(원본 경로·시각)는 보조 정보다. 메타가 없거나 깨졌더라도
//! 복구는 성립해야 하므로 [`AutosaveStore::read()`] 는 본문만 있으면 [`Snapshot`] 을 돌려주고
//! `meta_intact = false` 로 그 사실을 알린다. (복구 프롬프트 문구 결정은 표면 계층 몫이다.)

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::fs_atomic::write_atomic;
use crate::paths::{PgmlPaths, SESSION_FILE_NAME, SESSION_META_FILE_NAME};

/// 계약 기본 idle 임계(ms) — 편집 정지 후 이 시간이 지나야 스냅샷 후보가 된다.
pub const DEFAULT_IDLE_MS: u64 = 2_000;
/// 계약 기본 최소 간격(ms) — 스냅샷 사이 최소 5초 스로틀.
pub const DEFAULT_MIN_INTERVAL_MS: u64 = 5_000;

/// 자동 저장 판정 정책 (ADR-S7 §2.5).
///
/// 값은 계약 기본값([`DEFAULT_IDLE_MS`]·[`DEFAULT_MIN_INTERVAL_MS`])을 쓰되, 테스트가
/// 임계를 좁혀 경계 조건을 고정할 수 있도록 필드로 열어 둔다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutosavePolicy {
    pub idle_ms: u64,
    pub min_interval_ms: u64,
}

impl Default for AutosavePolicy {
    fn default() -> Self {
        Self {
            idle_ms: DEFAULT_IDLE_MS,
            min_interval_ms: DEFAULT_MIN_INTERVAL_MS,
        }
    }
}

impl AutosavePolicy {
    /// 스냅샷을 지금 기록해야 하는지 판정한다(**순수 함수** — 시각은 호출자가 주입).
    ///
    /// | 조건 | 결과 | 근거 |
    /// |---|---|---|
    /// | `dirty == false` | 거짓 | 저장할 변경이 없다 |
    /// | 편집 시각 없음 | 거짓 | 아직 편집이 시작되지 않았다 |
    /// | `now - last_edit < idle_ms` | 거짓 | 타이핑이 계속되는 중 |
    /// | `now - last_snapshot < min_interval_ms` | 거짓 | 스로틀(디스크 I/O 폭주 방지) |
    /// | 그 외 | 참 | 2초 idle + 5초 간격을 모두 만족 |
    ///
    /// Why `saturating_sub`: 시계 역행(NTP 보정·수동 변경)이나 동일 타임스탬프에서
    /// 언더플로로 "즉시 참"이 되는 오판을 막는다 — 역행 시에는 안전측(기록 안 함)으로 둔다.
    pub fn should_snapshot(
        &self,
        now_ms: u64,
        last_edit_at_ms: Option<u64>,
        last_snapshot_at_ms: Option<u64>,
        dirty: bool,
    ) -> bool {
        if !dirty {
            return false;
        }
        let Some(last_edit) = last_edit_at_ms else {
            return false;
        };
        if now_ms.saturating_sub(last_edit) < self.idle_ms {
            return false;
        }
        if let Some(last_snapshot) = last_snapshot_at_ms
            && now_ms.saturating_sub(last_snapshot) < self.min_interval_ms
        {
            return false;
        }
        true
    }
}

/// 자동 저장 스케줄 상태 — 시간 기록만 보관하고 타이머는 소유하지 않는다 (`S7-4c`).
///
/// # 왜 순수 상태 기계인가
///
/// "디바운스 통과 후 2초 idle → 1회 기록, 최소 5초 간격" 규칙은 **시각 비교**만으로 결정된다.
/// Slint `Timer` 를 이 구조체에 넣으면 GUI 없이 검증할 수 없게 되므로, 여기서는
/// [`Self::next_delay_ms()`] 로 **대기 시간**만 돌려주고 타이머 재예약은 호출자가 한다.
///
/// # 스로틀 재예약이 필요한 이유
///
/// 스로틀(5초) 미달로 기록을 건너뛰었을 때 타이머를 그냥 끄면, 사용자가 그 시점에 타이핑을
/// 멈춘 경우 **다음 편집이 올 때까지 스냅샷이 영원히 없다** — 강제 종료 시 데이터가 사라진다.
/// 그래서 남은 간격을 `Some(ms)` 로 돌려주어 재예약을 강제한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutosaveSchedule {
    policy: AutosavePolicy,
    /// 마지막 편집 시각(epoch ms). `None` = 아직 편집이 없다.
    last_edit_at_ms: Option<u64>,
    /// 마지막 스냅샷 기록 시각(epoch ms). `None` = 이번 세션에서 기록한 적 없다.
    last_snapshot_at_ms: Option<u64>,
}

impl Default for AutosaveSchedule {
    fn default() -> Self {
        Self::new(AutosavePolicy::default())
    }
}

impl AutosaveSchedule {
    /// 정책을 지정해 스케줄을 만든다(테스트는 임계를 좁힌 정책을 주입한다).
    pub fn new(policy: AutosavePolicy) -> Self {
        Self {
            policy,
            last_edit_at_ms: None,
            last_snapshot_at_ms: None,
        }
    }

    /// 이 스케줄이 쓰는 정책(idle 임계 = 타이머 초기 지연).
    pub fn policy(&self) -> AutosavePolicy {
        self.policy
    }

    /// 마지막 편집 시각.
    pub fn last_edit_at_ms(&self) -> Option<u64> {
        self.last_edit_at_ms
    }

    /// 마지막 스냅샷 기록 시각.
    pub fn last_snapshot_at_ms(&self) -> Option<u64> {
        self.last_snapshot_at_ms
    }

    /// 편집 1건을 기록한다 — 편집 진입점(`sync_document`·`apply_history_state`)이 호출한다.
    pub fn note_edit(&mut self, now_ms: u64) {
        self.last_edit_at_ms = Some(now_ms);
    }

    /// 스냅샷 기록 성공을 기록한다. **실패한 쓰기는 호출하면 안 된다** —
    /// 실패를 성공으로 기록하면 5초 스로틀이 잘못 걸려 복구 자산이 늦어진다.
    pub fn note_snapshot(&mut self, now_ms: u64) {
        self.last_snapshot_at_ms = Some(now_ms);
    }

    /// 문서가 교체(신규·복구·열기)되면 시간 기록을 폐기한다.
    ///
    /// Why: 이전 문서의 스냅샷 시각이 남아 있으면 새 문서의 첫 스냅샷이 스로틀에 걸린다.
    pub fn reset(&mut self) {
        self.last_edit_at_ms = None;
        self.last_snapshot_at_ms = None;
    }

    /// 스냅샷 후보인지 판정한다(계약 원시 함수에 위임).
    pub fn should_snapshot(&self, now_ms: u64, dirty: bool) -> bool {
        self.policy.should_snapshot(
            now_ms,
            self.last_edit_at_ms,
            self.last_snapshot_at_ms,
            dirty,
        )
    }

    /// 다음 tick 까지의 대기 시간을 판정한다 — **순수 함수**.
    ///
    /// | 반환 | 의미 |
    /// |---|---|
    /// | `Some(0)` | 지금 스냅샷을 기록한다 |
    /// | `Some(ms)` | `ms` 뒤에 다시 tick 한다(아직 idle/스로틀 미충족 — 재예약 필수) |
    /// | `None` | 스냅샷 필요 없음 → 타이머를 끈다(dirty 아님 또는 편집 이력 없음) |
    pub fn next_delay_ms(&self, now_ms: u64, dirty: bool) -> Option<u64> {
        if !dirty {
            return None;
        }
        let last_edit = self.last_edit_at_ms?;
        let idle_elapsed = now_ms.saturating_sub(last_edit);
        if idle_elapsed < self.policy.idle_ms {
            return Some(self.policy.idle_ms - idle_elapsed);
        }
        if let Some(last_snapshot) = self.last_snapshot_at_ms {
            let since_snapshot = now_ms.saturating_sub(last_snapshot);
            if since_snapshot < self.policy.min_interval_ms {
                return Some(self.policy.min_interval_ms - since_snapshot);
            }
        }
        Some(0)
    }
}

/// 스냅샷 메타 — 원본 경로·스냅샷 시각(ADR-S7 §2.5).
///
/// `serde(default)` 인 이유: 구버전/부분 손상 메타를 읽을 때 파싱 전체를 실패시키지 않고
/// 부족한 필드만 기본값으로 채워 복구를 성립시킨다.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionMeta {
    /// 스냅샷 시점의 원본 파일 경로(저장된 적 없는 신규 문서면 `None`).
    #[serde(default)]
    pub original_path: Option<String>,
    /// 스냅샷 생성 시각(epoch ms).
    #[serde(default)]
    pub snapshot_at_ms: u64,
}

/// 읽어낸 스냅샷 — 본문 + 메타 + 메타 신뢰 여부.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// 원문 그대로의 PGML 본문.
    pub source: String,
    /// 메타(없거나 깨졌으면 기본값).
    pub meta: SessionMeta,
    /// 메타 파일을 정상 파싱했는지. `false` 면 본문만 신뢰한다.
    pub meta_intact: bool,
}

impl Snapshot {
    /// 복구 시 되돌릴 원본 경로(메타가 온전할 때만 `Some`).
    ///
    /// Why: 본문만 신뢰하는 경우(`meta_intact == false`) 엉뚱한 경로로 저장되면 안 되므로
    /// 표면 계층이 이 값을 그대로 쓰지 않고 `meta_intact` 를 함께 판단한다.
    pub fn original_path(&self) -> Option<&Path> {
        if !self.meta_intact {
            return None;
        }
        self.meta.original_path.as_deref().map(Path::new)
    }
}

/// 스냅샷 저장소 — 본문·메타의 쓰기·읽기·삭제만 담당한다.
///
/// 경로를 생성자로 주입받는 이유: 단위 테스트가 실제 캐시 디렉터리를 건드리지 않고
/// `.local_data` 아래 격리 경로로 규칙을 검증하기 위해서다(S7-4a 완료 기준).
#[derive(Debug, Clone)]
pub struct AutosaveStore {
    snapshot_path: PathBuf,
    meta_path: PathBuf,
}

impl AutosaveStore {
    /// 경로 집합에서 저장소를 만든다 — 앱 경로는 항상 이 생성자를 쓴다(ADR-S7 §2.3).
    pub fn from_paths(paths: &PgmlPaths) -> Self {
        Self::new(paths.session_snapshot_path(), paths.session_meta_path())
    }

    /// 명시 경로로 저장소를 만든다(테스트 격리·복구 시나리오 재현용).
    pub fn new(snapshot_path: PathBuf, meta_path: PathBuf) -> Self {
        Self {
            snapshot_path,
            meta_path,
        }
    }

    /// 자동 저장 디렉터리에서 계약 파일명으로 저장소를 만든다.
    pub fn in_dir(dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        Self::new(
            dir.join(SESSION_FILE_NAME),
            dir.join(SESSION_META_FILE_NAME),
        )
    }

    /// 스냅샷 본문 경로.
    pub fn snapshot_path(&self) -> &Path {
        &self.snapshot_path
    }

    /// 스냅샷 메타 경로.
    pub fn meta_path(&self) -> &Path {
        &self.meta_path
    }

    /// 복구 후보가 존재하는지 — **본문 기준**이다(메타만 남은 상태는 복구 대상이 아니다).
    pub fn exists(&self) -> bool {
        self.snapshot_path.is_file()
    }

    /// 스냅샷을 원자적으로 기록한다.
    ///
    /// 순서 계약: **본문 먼저, 메타 마지막**. Why: 메타를 먼저 쓰면 본문이 없는 상태에서
    /// [`Self::exists()`] 가 참이 되어 "복구 가능"으로 오판하는 창(window)이 생긴다.
    pub fn write(
        &self,
        source: &str,
        original_path: Option<&Path>,
        snapshot_at_ms: u64,
    ) -> io::Result<()> {
        write_atomic(&self.snapshot_path, source)?;
        let meta = SessionMeta {
            original_path: original_path.map(|p| p.to_string_lossy().into_owned()),
            snapshot_at_ms,
        };
        let json = serde_json::to_string_pretty(&meta)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        write_atomic(&self.meta_path, &json)
    }

    /// 스냅샷을 읽는다. 본문이 없거나 읽을 수 없으면 `None`.
    ///
    /// 메타 실패는 복구 실패가 아니다 — 기본 메타 + `meta_intact = false` 로 돌려준다.
    pub fn read(&self) -> Option<Snapshot> {
        let source = fs::read_to_string(&self.snapshot_path).ok()?;
        let parsed = fs::read_to_string(&self.meta_path)
            .ok()
            .and_then(|content| serde_json::from_str::<SessionMeta>(&content).ok());
        let (meta, meta_intact) = match parsed {
            Some(meta) => (meta, true),
            None => (SessionMeta::default(), false),
        };
        Some(Snapshot {
            source,
            meta,
            meta_intact,
        })
    }

    /// 스냅샷(본문+메타)을 삭제한다 — 정상 저장·신규 문서·폐기 선택의 3개 트리거가 공유한다.
    ///
    /// 없는 파일은 성공으로 본다(멱등). Why: 삭제 트리거가 중복 발화해도 실패 토스트가
    /// 뜨지 않아야 한다.
    pub fn delete(&self) -> io::Result<()> {
        remove_if_exists(&self.snapshot_path)?;
        remove_if_exists(&self.meta_path)
    }
}

/// 스냅샷 삭제 트리거 3종 (ADR-S7 §2.5).
///
/// Why 열거형인가: 세 조건은 **"언제 지우는가"** 만 다르고 "무엇을 지우는가"(본문+메타)는 같다.
/// 호출 지점을 열거형으로 고정해 두면 조건이 늘거나 줄 때 `grep` 으로 전수 확인할 수 있고,
/// 테스트가 세 트리거를 한 번에 열거해 수렴성을 고정할 수 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotDeleteTrigger {
    /// ① 정상 저장 성공 — 스냅샷은 더 이상 복구 대상이 아니다.
    SaveSucceeded,
    /// ② 신규 문서 생성 — 이전 세션의 잔여 스냅샷을 남기지 않는다.
    NewDocument,
    /// ③ 복구 프롬프트에서 폐기 선택 — 다음 실행에서 재프롬프트하지 않는다.
    DiscardRecovery,
}

/// 삭제 조건 3종을 단일 삭제 동작으로 수렴시킨다(멱등).
///
/// Why 인자 `trigger` 를 소비하는가: 조건별 분기를 지금 만들지 않는다는 결정을 타입으로
/// 드러내기 위해서다. 세 갈래가 같은 팔(arm)로 묶여 있으므로 "무엇이든 동일하게 삭제"가
/// 코드에 명시된다.
pub fn delete_snapshot_on(store: &AutosaveStore, trigger: SnapshotDeleteTrigger) -> io::Result<()> {
    match trigger {
        SnapshotDeleteTrigger::SaveSucceeded
        | SnapshotDeleteTrigger::NewDocument
        | SnapshotDeleteTrigger::DiscardRecovery => store.delete(),
    }
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// 현재 시각(epoch ms) — 판정 함수에 주입하기 위한 유일한 시간 출처.
///
/// Why: 판정을 순수하게 유지하려면 "지금"을 아는 지점이 한 곳뿐이어야 한다.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 전역 규칙상 테스트 산출물은 `.local_data` 아래에만 만든다(config.rs 선례와 동일).
    struct TempStore {
        root: PathBuf,
        store: AutosaveStore,
    }

    impl TempStore {
        fn new(label: &str) -> Self {
            let root = PathBuf::from(crate::paths::LEGACY_DATA_DIR)
                .join("s7_tests")
                .join(format!("autosave_{}_{}", label, std::process::id()));
            let _ = fs::remove_dir_all(&root);
            Self {
                store: AutosaveStore::in_dir(root.join("autosave")),
                root,
            }
        }
    }

    impl Drop for TempStore {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    // ── AutosavePolicy 판정 ──────────────────────────────────────

    #[test]
    fn policy_defaults_match_contract() {
        let policy = AutosavePolicy::default();
        assert_eq!(policy.idle_ms, 2_000);
        assert_eq!(policy.min_interval_ms, 5_000);
    }

    #[test]
    fn clean_document_never_snapshots() {
        let policy = AutosavePolicy::default();
        assert!(!policy.should_snapshot(10_000, Some(0), None, false));
    }

    #[test]
    fn no_edit_history_never_snapshots() {
        let policy = AutosavePolicy::default();
        assert!(!policy.should_snapshot(10_000, None, None, true));
    }

    #[test]
    fn typing_does_not_snapshot_before_idle() {
        let policy = AutosavePolicy::default();
        // 마지막 편집 후 1.9초 → 아직 idle 미충족.
        assert!(!policy.should_snapshot(1_900, Some(0), None, true));
        // 2.0초 정확히 도달 → 계약상 스냅샷 후보다.
        assert!(policy.should_snapshot(2_000, Some(0), None, true));
    }

    #[test]
    fn idle_without_previous_snapshot_always_passes() {
        let policy = AutosavePolicy::default();
        assert!(policy.should_snapshot(50_000, Some(1_000), None, true));
    }

    #[test]
    fn throttle_blocks_snapshot_inside_min_interval() {
        let policy = AutosavePolicy::default();
        // 직전 스냅샷 5초 전 → 4.9초 경과는 스로틀 미달.
        assert!(!policy.should_snapshot(4_900, Some(0), Some(0), true));
        // 5초 정확히 경과 → 통과.
        assert!(policy.should_snapshot(5_000, Some(0), Some(0), true));
    }

    #[test]
    fn clock_rollback_is_conservative() {
        let policy = AutosavePolicy::default();
        // now < last_edit / now < last_snapshot (시계 역행) → 기록하지 않는다(안전측).
        assert!(!policy.should_snapshot(100, Some(5_000), None, true));
        assert!(!policy.should_snapshot(100, Some(0), Some(5_000), true));
    }

    #[test]
    fn narrow_thresholds_are_honoured() {
        let policy = AutosavePolicy {
            idle_ms: 10,
            min_interval_ms: 20,
        };
        assert!(!policy.should_snapshot(109, Some(100), None, true));
        assert!(policy.should_snapshot(110, Some(100), None, true));
        assert!(!policy.should_snapshot(119, Some(100), Some(100), true));
        assert!(policy.should_snapshot(120, Some(100), Some(100), true));
    }

    // ── AutosaveSchedule (S7-4c — 디바운스 재사용 스케줄) ─────────

    #[test]
    fn schedule_defaults_to_contract_idle() {
        let s = AutosaveSchedule::default();
        assert_eq!(s.policy().idle_ms, DEFAULT_IDLE_MS);
        assert_eq!(s.last_edit_at_ms(), None);
        assert_eq!(s.last_snapshot_at_ms(), None);
    }

    #[test]
    fn schedule_waits_for_idle_then_ready() {
        let mut s = AutosaveSchedule::default();
        s.note_edit(1_000);
        // 편집 직후: idle 2초까지 2,000ms 남음 → 재예약 필수(0 이 아니다).
        assert_eq!(s.next_delay_ms(1_000, true), Some(2_000));
        assert_eq!(s.next_delay_ms(2_999, true), Some(1));
        // 정확히 2초 idle → 기록 시점.
        assert_eq!(s.next_delay_ms(3_000, true), Some(0));
    }

    #[test]
    fn schedule_throttle_returns_remaining_ms_not_none() {
        let mut s = AutosaveSchedule::default();
        s.note_edit(0);
        s.note_snapshot(2_000);
        // 스냅샷 4.5초 경과 → 5초 스로틀 미달이므로 남은 500ms 를 돌려준다.
        // Why `Some(..)` 이어야 하는가: `None` 이면 타이머가 꺼져 그 편집이 영영 스냅샷되지 않는다.
        s.note_edit(4_000);
        assert_eq!(s.next_delay_ms(6_500, true), Some(500));
        assert_eq!(s.next_delay_ms(7_000, true), Some(0));
    }

    #[test]
    fn schedule_is_quiet_when_clean_or_unedited() {
        let mut s = AutosaveSchedule::default();
        // 편집 이력 없음 → 타이머를 켤 이유가 없다.
        assert_eq!(s.next_delay_ms(10_000, true), None);
        s.note_edit(0);
        // 저장 직후(dirty=false) → 스냅샷 대상이 아니다.
        assert_eq!(s.next_delay_ms(10_000, false), None);
    }

    #[test]
    fn schedule_reset_clears_timing() {
        let mut s = AutosaveSchedule::default();
        s.note_edit(0);
        s.note_snapshot(2_000);
        s.reset();
        assert_eq!(s.last_edit_at_ms(), None);
        assert_eq!(s.last_snapshot_at_ms(), None);
        assert_eq!(s.next_delay_ms(100_000, true), None);
    }

    #[test]
    fn schedule_agrees_with_policy_primitive() {
        let mut s = AutosaveSchedule::default();
        s.note_edit(1_000);
        s.note_snapshot(9_000);
        for now in [1_000, 2_999, 3_000, 9_500, 20_000] {
            let ready = s.next_delay_ms(now, true) == Some(0);
            assert_eq!(ready, s.should_snapshot(now, true), "now={now} 불일치");
        }
    }

    // ── AutosaveStore I/O ────────────────────────────────────────

    #[test]
    fn from_paths_uses_cache_autosave_contract_paths() {
        // Why OS 를 명시하는가: 이 계약은 XDG 규약 자체를 검증한다 — 러너 OS 에 좌우되면 안 된다.
        let paths = PgmlPaths::resolve_for(crate::paths::TargetOs::Linux, |key| match key {
            "XDG_CACHE_HOME" => Some("/cache".to_string()),
            "HOME" => Some("/home/u".to_string()),
            _ => None,
        });
        let store = AutosaveStore::from_paths(&paths);
        assert_eq!(
            store.snapshot_path(),
            Path::new("/cache/pgml-editor/autosave/session.pgml")
        );
        assert_eq!(
            store.meta_path(),
            Path::new("/cache/pgml-editor/autosave/session.json")
        );
    }

    #[test]
    fn write_then_read_roundtrips_body_and_meta() {
        let t = TempStore::new("roundtrip");
        assert!(!t.store.exists(), "초기에는 스냅샷이 없어야 한다");

        t.store
            .write("[H1]제목\n본문", Some(Path::new("/docs/a.pgml")), 1_700)
            .expect("write");

        assert!(t.store.exists());
        let snapshot = t.store.read().expect("read");
        assert_eq!(snapshot.source, "[H1]제목\n본문");
        assert!(snapshot.meta_intact);
        assert_eq!(snapshot.meta.snapshot_at_ms, 1_700);
        assert_eq!(snapshot.original_path(), Some(Path::new("/docs/a.pgml")));
    }

    #[test]
    fn new_document_snapshot_has_no_original_path() {
        let t = TempStore::new("no_path");
        t.store.write("본문", None, 10).expect("write");
        let snapshot = t.store.read().expect("read");
        assert!(snapshot.meta_intact);
        assert_eq!(snapshot.original_path(), None);
    }

    #[test]
    fn missing_snapshot_reads_none() {
        let t = TempStore::new("missing");
        assert!(t.store.read().is_none());
    }

    #[test]
    fn corrupt_meta_still_recovers_body() {
        let t = TempStore::new("corrupt_meta");
        t.store
            .write("본문", Some(Path::new("/docs/a.pgml")), 10)
            .expect("write");
        fs::write(t.store.meta_path(), "{ broken json").expect("overwrite meta");

        let snapshot = t.store.read().expect("본문은 살아 있어야 한다");
        assert_eq!(snapshot.source, "본문");
        assert!(!snapshot.meta_intact, "깨진 메타는 신뢰하지 않는다");
        assert_eq!(
            snapshot.original_path(),
            None,
            "깨진 메타의 경로로 저장 유도 금지"
        );
    }

    #[test]
    fn missing_meta_still_recovers_body() {
        let t = TempStore::new("missing_meta");
        t.store.write("본문", None, 10).expect("write");
        fs::remove_file(t.store.meta_path()).expect("remove meta");

        let snapshot = t.store.read().expect("본문은 살아 있어야 한다");
        assert!(!snapshot.meta_intact);
        assert_eq!(snapshot.meta.snapshot_at_ms, 0);
    }

    #[test]
    fn delete_removes_both_files_and_is_idempotent() {
        let t = TempStore::new("delete");
        t.store.write("본문", None, 10).expect("write");
        t.store.delete().expect("delete 1");
        assert!(!t.store.exists());
        assert!(!t.store.meta_path().exists());
        // 두 번째 삭제도 성공해야 한다(삭제 트리거 중복 발화 대비).
        t.store.delete().expect("delete 2");
    }

    #[test]
    fn write_creates_missing_autosave_directory() {
        let t = TempStore::new("mkdir");
        assert!(!t.store.snapshot_path().exists());
        t.store.write("본문", None, 10).expect("write");
        assert!(t.store.snapshot_path().is_file());
        assert!(t.store.meta_path().is_file());
    }

    #[test]
    fn overwrite_replaces_previous_snapshot() {
        let t = TempStore::new("overwrite");
        t.store.write("첫 번째", None, 10).expect("write 1");
        t.store.write("두 번째", None, 20).expect("write 2");
        let snapshot = t.store.read().expect("read");
        assert_eq!(snapshot.source, "두 번째");
        assert_eq!(snapshot.meta.snapshot_at_ms, 20);
    }

    // ── 삭제 조건 3종 (ADR-S7 §2.5) ───────────────────────────────

    /// 세 트리거 모두 "본문+메타 삭제"로 수렴해야 한다 — 조건 차이는 호출 지점에만 있다.
    #[test]
    fn all_three_delete_triggers_remove_snapshot() {
        for trigger in [
            SnapshotDeleteTrigger::SaveSucceeded,
            SnapshotDeleteTrigger::NewDocument,
            SnapshotDeleteTrigger::DiscardRecovery,
        ] {
            let t = TempStore::new("trigger");
            t.store
                .write("본문", Some(Path::new("/docs/a.pgml")), 10)
                .expect("write");
            assert!(t.store.exists(), "{trigger:?} 전에는 스냅샷이 있어야 한다");
            delete_snapshot_on(&t.store, trigger).expect("delete");
            assert!(!t.store.exists(), "{trigger:?} 후 본문이 삭제되어야 한다");
            assert!(
                !t.store.meta_path().exists(),
                "{trigger:?} 후 메타도 삭제되어야 한다"
            );
            // 멱등 — 중복 발화해도 실패하지 않는다.
            delete_snapshot_on(&t.store, trigger).expect("delete idempotent");
        }
    }

    /// 삭제 조건 ①이 발화하지 않은 경우(편집 중)에는 복구 후보가 남아 있어야 한다.
    #[test]
    fn snapshot_survives_without_a_delete_trigger() {
        let t = TempStore::new("survive");
        t.store.write("본문", None, 10).expect("write");
        assert!(
            t.store.read().is_some(),
            "삭제 트리거 없이는 복구 후보 유지"
        );
    }

    #[test]
    fn now_ms_is_monotonic_positive() {
        // Why: 판정 함수의 시간 출처가 0 으로 고정되면 2초 idle 규칙이 영원히 성립하지 않는다.
        assert!(now_ms() > 0);
    }
}
