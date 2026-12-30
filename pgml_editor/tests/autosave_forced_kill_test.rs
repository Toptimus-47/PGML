//! 강제 종료(크래시) 복구 회귀 — Sprint 7 `S7-4c` / ADR-S7 §2.5.
//!
//! # 이 테스트가 고정하는 것
//!
//! "강제 종료" 는 프로세스가 삭제·정리 없이 사라진 상태다. GUI 없이 재현하려면
//! **① 스냅샷이 실제로 디스크에 남아 있고 ② 재시작 시퀀스가 그것을 복구 후보로 인정하며
//! ③ 마지막 편집 내용이 손실되지 않는다**는 세 가지만 확인하면 된다.
//!
//! 스케줄 판정([`AutosaveSchedule`])은 순수 함수이므로 시각을 직접 주입해
//! "idle 도달 → 기록", "스로틀 미달 → 재예약(기록 보류)" 을 결정적으로 재현한다.
//!
//! 테스트 산출물은 전역 규칙대로 `.local_data` 아래에만 만들고 종료 시 삭제한다.

use std::fs;
use std::path::{Path, PathBuf};

use pgml_editor::autosave::{
    AutosavePolicy, AutosaveSchedule, AutosaveStore, Snapshot, SnapshotDeleteTrigger,
    delete_snapshot_on,
};
use pgml_editor::i18n::Locale;
use pgml_editor::paths::LEGACY_DATA_DIR;
use pgml_editor::startup::{
    RecoveryChoice, RecoveryPrompt, StartupDocument, decide_document, inspect_recovery,
    resolve_recovery,
};

/// `.local_data/s7_tests/` 아래 격리 디렉터리 — 병렬 실행 충돌을 피하려고 라벨+pid 를 쓴다.
struct TempDir {
    root: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let root = PathBuf::from(LEGACY_DATA_DIR)
            .join("s7_tests")
            .join(format!("forced_kill_{}_{}", label, std::process::id()));
        let _ = fs::remove_dir_all(&root);
        Self { root }
    }

    /// 앱과 같은 레이아웃(`autosave/session.pgml` + `session.json`)의 저장소를 만든다.
    fn store(&self) -> AutosaveStore {
        AutosaveStore::in_dir(self.root.join("autosave"))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// 고정 선택을 돌려주는 프롬프트 더블 — 사용자 입력 없이 3분기를 재현한다.
struct FixedPrompt(RecoveryChoice);

impl RecoveryPrompt for FixedPrompt {
    fn ask(&self, _snapshot: &Snapshot, _locale: Locale) -> RecoveryChoice {
        self.0
    }
}

#[test]
fn forced_kill_after_idle_leaves_recoverable_snapshot() {
    let tmp = TempDir::new("idle");
    let store = tmp.store();
    let mut schedule = AutosaveSchedule::new(AutosavePolicy {
        idle_ms: 2_000,
        min_interval_ms: 5_000,
    });

    // 편집 1건 → idle 2초 전에는 기록하지 않는다.
    schedule.note_edit(1_000);
    assert_eq!(schedule.next_delay_ms(1_000, true), Some(2_000));
    assert_eq!(schedule.next_delay_ms(2_999, true), Some(1));
    // idle 도달 → 기록 시점.
    assert_eq!(schedule.next_delay_ms(3_000, true), Some(0));

    let source = "[H1] 보고서\n\n강제 종료 직전 내용\n";
    store
        .write(source, Some(Path::new("/docs/report.pgml")), 3_000)
        .expect("스냅샷 쓰기");
    schedule.note_snapshot(3_000);

    // ── 강제 종료: 정리 루틴 없이 프로세스가 사라진 상태 ──
    // 아무 것도 삭제하지 않는다.

    // 재시작 ① 스냅샷 존재 검사 → 후보 채택 가능
    let candidate = inspect_recovery(&store).expect("복구 후보가 남아 있어야 한다");
    assert_eq!(candidate.source, source, "본문은 바이트 동일해야 한다");
    assert!(candidate.meta_intact, "본문·메타 모두 정상 기록");
    assert_eq!(
        candidate.original_path(),
        Some(Path::new("/docs/report.pgml"))
    );

    // 재시작 ② 문서 결정 → 복구본 + 원본 경로 + 저장 유도(dirty)
    let document = decide_document(Some(candidate), None);
    let StartupDocument::Recovered {
        source: recovered,
        original_path,
    } = &document
    else {
        panic!("복구 후보가 있으면 Recovered 여야 한다");
    };
    assert_eq!(recovered, source);
    assert_eq!(
        original_path.as_deref(),
        Some(Path::new("/docs/report.pgml"))
    );

    let view = document.view();
    assert!(view.is_dirty, "복구본은 저장 전까지 dirty 여야 한다");
    assert_eq!(
        view.document_path.as_deref(),
        Some(Path::new("/docs/report.pgml"))
    );
    assert_eq!(view.file_name, "report.pgml");
}

#[test]
fn throttled_second_edit_is_not_lost_before_kill() {
    let tmp = TempDir::new("throttle");
    let store = tmp.store();
    let mut schedule = AutosaveSchedule::default();

    // 첫 편집 → 2초 idle 에서 첫 스냅샷.
    schedule.note_edit(0);
    store.write("첫 내용\n", None, 2_000).expect("1차 스냅샷");
    schedule.note_snapshot(2_000);

    // 4초에 두 번째 편집(스냅샷 후 2초 경과 — 5초 스로틀 미달).
    schedule.note_edit(4_000);
    // 6.5초: idle 은 만족하지만 스로틀 미달 → **0 이 아니라 남은 500ms** 를 돌려준다.
    // (None 이면 타이머가 꺼져 이 편집은 영영 기록되지 않는다 = 강제 종료 시 손실.)
    assert_eq!(schedule.next_delay_ms(6_500, true), Some(500));
    // 재예약된 tick: 7초에 스로틀 만족 → 기록.
    assert_eq!(schedule.next_delay_ms(7_000, true), Some(0));

    store
        .write("두 번째 편집\n", None, 7_000)
        .expect("2차 스냅샷");
    schedule.note_snapshot(7_000);

    // ── 강제 종료 → 재시작: 마지막 편집 내용이 살아 있어야 한다 ──
    let snapshot = inspect_recovery(&store).expect("복구 후보 존재");
    assert_eq!(snapshot.source, "두 번째 편집\n");
    assert_eq!(snapshot.meta.snapshot_at_ms, 7_000);
}

#[test]
fn discard_on_prompt_deletes_snapshot_and_stops_reprompt() {
    let tmp = TempDir::new("discard");
    let store = tmp.store();
    store.write("미저장 내용\n", None, 1_000).expect("스냅샷");

    let candidate = inspect_recovery(&store).expect("후보 존재");
    let outcome = resolve_recovery(
        &store,
        Some(candidate),
        &FixedPrompt(RecoveryChoice::Discard),
        Locale::Ko,
    );

    assert!(outcome.recovered.is_none(), "폐기 선택은 복구하지 않는다");
    assert!(
        inspect_recovery(&store).is_none(),
        "폐기 후에는 다음 실행에서 다시 묻지 않아야 한다(삭제 조건 ③)"
    );
}

#[test]
fn defer_keeps_snapshot_for_next_run() {
    let tmp = TempDir::new("defer");
    let store = tmp.store();
    store.write("보류될 내용\n", None, 1_000).expect("스냅샷");

    let candidate = inspect_recovery(&store).expect("후보 존재");
    let outcome = resolve_recovery(
        &store,
        Some(candidate),
        &FixedPrompt(RecoveryChoice::Defer),
        Locale::Ko,
    );

    assert!(
        outcome.recovered.is_none(),
        "보류는 이번 실행에서 복구하지 않는다"
    );
    let kept = inspect_recovery(&store).expect("보류는 스냅샷을 보존해야 한다");
    assert_eq!(kept.source, "보류될 내용\n");
}

#[test]
fn save_success_before_kill_leaves_no_snapshot() {
    let tmp = TempDir::new("saved");
    let store = tmp.store();
    store
        .write("저장에 성공한 내용\n", None, 1_000)
        .expect("스냅샷");

    // 정상 저장 성공 → 스냅샷은 더 이상 복구 대상이 아니다(삭제 조건 ①).
    delete_snapshot_on(&store, SnapshotDeleteTrigger::SaveSucceeded).expect("삭제");

    assert!(
        inspect_recovery(&store).is_none(),
        "저장 성공 후 강제 종료되어도 복구 프롬프트가 뜨면 안 된다"
    );
}
