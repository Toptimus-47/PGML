//! 시작 시퀀스 — Sprint 7 `S7-4b` / ADR-S7 §2.5 (`D9=A`).
//!
//! # 왜 단계를 함수로 쪼개는가
//!
//! 계약 §2.5 의 시작 시퀀스는 6단계다 — ① 경로 해석 ② prefs 로드 ③ 스냅샷 존재 검사
//! ④ 복구/폐기 프롬프트 ⑤ 문서 결정 ⑥ 핸들러 등록. S8 은 로케일 로드를 **②와 ③ 사이**에
//! 삽입해야 하므로, 단계마다 함수를 하나씩 두어 S8 이 [`load_configuration()`] 호출 지점
//! **1곳만** 수정하게 한다(R4 — `main.rs` 가 D7·D9·로케일 3중 개정 지점이 되는 위험 완화).
//!
//! # GUI 경계
//!
//! 프롬프트는 [`RecoveryPrompt`] 트레이트로 **주입**한다. rfd 대화상자는 `main.rs` 가 제공하고,
//! 이 모듈은 "복구/폐기/보류" 판정과 그에 따른 스냅샷 삭제(삭제 조건 ③)만 책임진다.
//! 덕분에 ③④⑤ 불변식을 GUI 없이 단위 테스트로 고정할 수 있다.
//!
//! # 순서 근거
//!
//! 복구가 시작 문서보다 **우선**한다(ADR-S7 §2.5). 편집 중 강제 종료된 사용자의 작업을
//! 기본 문서로 덮어쓰면 복구 자체가 무의미해지기 때문이다.

use std::path::{Path, PathBuf};

use crate::MainWindow;
use crate::autosave::{AutosaveStore, Snapshot, SnapshotDeleteTrigger, delete_snapshot_on};
use crate::config::{self, MigrationOutcome, Preferences, PrefsLoad};
use crate::handlers::EditorHandlers;
use crate::i18n::{self, Locale};
use crate::paths::PgmlPaths;

/// 리포 로컬 개발 문서 경로 — **개발 빌드에서만** 시도한다.
///
/// Why 개발 전용인가: 설치된 앱의 CWD 는 `/usr/bin`·`Program Files` 등이라 이 상대 경로는
/// 항상 실패한다. 릴리스에서 시도하면 **매 실행마다** 폴백 알림이 뜨고 동작이 실행 위치에
/// 종속된다 — 배포물에서 시작 문서는 임베디드 기본 문서다.
pub const START_DOC_PATH: &str = "Documents/PGML_Specification.PGML";
/// 임베디드 기본 문서 — 릴리스 빌드의 시작 문서이자 개발 빌드의 폴백.
pub const FALLBACK_DOC: &str = include_str!("../assets/welcome.pgml");
/// 신규·미저장 문서의 표시명.
pub const UNTITLED_NAME: &str = "Untitled.pgml";

// i18n:S8 — 복구·마이그레이션 결과 알림은 카탈로그 키로만 보관한다 (S8-4).
// Why 키 상수인가: 문구를 여기 두면 로케일을 탈 수 없다. 표시 시점에 `tr` 로 해석한다.
const KEY_NOTICE_RECOVERED: &str = "notice.recovered";
const KEY_NOTICE_DISCARDED: &str = "notice.discarded";
const KEY_NOTICE_DISCARD_FAILED: &str = "notice.discard_failed";
const KEY_NOTICE_DEFERRED: &str = "notice.deferred";
const KEY_NOTICE_ORIGIN_UNKNOWN: &str = "label.unnamed_document";
const KEY_NOTICE_START_FALLBACK: &str = "notice.start_fallback";
const KEY_NOTICE_MIGRATION_FAILED: &str = "toast.settings_migration_failed";
// Why 파일 열기 실패 키를 공유하는가: 사용자에게는 "지정한 문서를 열지 못했다"는 사실이
// 동일하므로 새 키를 만들면 카탈로그·JSON 3곳을 늘리는 비용만 생긴다.
const KEY_NOTICE_OPEN_FAILED: &str = "toast.load_failed";

/// 복구 프롬프트의 사용자 선택.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryChoice {
    /// 스냅샷을 문서로 채택한다.
    Recover,
    /// 스냅샷을 **삭제**한다(삭제 조건 ③).
    Discard,
    /// 판단을 미룬다 — 스냅샷은 보존하고 시작 문서로 진행한다.
    ///
    /// Why 폐기와 분리하는가: 대화상자를 닫는 행위(X·Esc)가 데이터 삭제로 이어지면
    /// 실수 한 번에 복구 자산이 사라진다. 삭제는 **명시적 폐기 선택**에만 묶는다.
    Defer,
}

/// 복구 프롬프트 주입 지점 — GUI 없이 분기를 테스트하기 위한 트레이트.
pub trait RecoveryPrompt {
    /// 스냅샷을 보여주고 사용자 선택을 받는다.
    ///
    /// Why 로케일을 넘기는가: 대화상자 문구는 표면이 만들고, 로케일은 시작 시퀀스가 안다(S8-4).
    fn ask(&self, snapshot: &Snapshot, locale: Locale) -> RecoveryChoice;
}

/// ④의 결과 — 채택된 스냅샷과 사용자에게 보여줄 알림 1건.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryOutcome {
    /// 복구하기로 한 스냅샷(폐기·보류·후보 없음이면 `None`).
    pub recovered: Option<Snapshot>,
    /// 표면 계층이 토스트로 표시할 문구.
    pub notice: Option<String>,
}

/// ⑤ 문서 결정 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupDocument {
    /// 복구 스냅샷을 문서로 채택했다.
    Recovered {
        source: String,
        /// 메타가 온전할 때만 `Some` — 깨진 메타의 경로로 저장을 유도하지 않는다.
        original_path: Option<PathBuf>,
    },
    /// CLI 인자로 지정된 문서를 열었다 — 파일 연결(`.desktop %F` / 레지스트리 / `CFBundleDocumentTypes`).
    Opened {
        source: String,
        /// 저장 대상 SSOT 경로.
        path: PathBuf,
    },
    /// 복구 없이 시작 문서로 시작한다.
    Fresh {
        source: String,
        /// **개발**용 리포 문서를 시도했다 실패했는지 — 릴리스 빌드에서는 항상 `false`.
        dev_doc_missing: bool,
    },
}

/// UI·핸들러에 반영할 시작 상태.
///
/// Why 별도 구조체인가: `MainWindow` 없이 "표시명·저장 경로·dirty 여부·라인"을 계산해
/// 두면 복구 시 `is_dirty = true`(저장 유도) 같은 계약을 단위 테스트로 고정할 수 있다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentView {
    pub text: String,
    pub lines: Vec<String>,
    pub file_name: String,
    pub document_path: Option<PathBuf>,
    pub is_dirty: bool,
}

impl StartupDocument {
    /// 문서 본문(표시·파싱 공용).
    pub fn source(&self) -> &str {
        match self {
            Self::Recovered { source, .. }
            | Self::Opened { source, .. }
            | Self::Fresh { source, .. } => source,
        }
    }

    /// UI·핸들러 반영용 뷰를 계산한다.
    pub fn view(&self) -> DocumentView {
        match self {
            Self::Recovered {
                source,
                original_path,
            } => DocumentView {
                text: source.clone(),
                lines: split_lines(source),
                file_name: original_path
                    .as_deref()
                    .and_then(file_name_of)
                    .unwrap_or(UNTITLED_NAME)
                    .to_string(),
                document_path: original_path.clone(),
                // Why: 복구본은 저장 전까지 원본 파일과 다르다 → dirty 로 두어 저장을 유도한다.
                is_dirty: true,
            },
            Self::Opened { source, path } => DocumentView {
                text: source.clone(),
                lines: split_lines(source),
                file_name: file_name_of(path).unwrap_or(UNTITLED_NAME).to_string(),
                document_path: Some(path.clone()),
                // Why: 방금 읽은 파일과 내용이 같다 — 저장을 유도할 이유가 없다.
                is_dirty: false,
            },
            Self::Fresh { source, .. } => DocumentView {
                text: source.clone(),
                lines: split_lines(source),
                file_name: UNTITLED_NAME.to_string(),
                document_path: None,
                is_dirty: false,
            },
        }
    }
}

// ── 시작 시퀀스 단계 함수 ─────────────────────────────────────────

/// ① 경로 해석 — 프로세스 환경을 읽는 유일한 지점.
pub fn resolve_paths() -> PgmlPaths {
    PgmlPaths::from_env()
}

/// ② 설정 로드(+구 경로 1회 마이그레이션 보고).
///
/// **S8 삽입 지점:** 로케일 로드는 이 호출 **직후**에 들어간다(설정 경로가 로케일 파일
/// 위치를 결정하므로 순서를 뒤집을 수 없다).
pub fn load_configuration(paths: &PgmlPaths) -> PrefsLoad {
    config::load_preferences_with_report(paths)
}

/// ③ 스냅샷 존재 검사 — **본문 기준**이다(메타만 남은 상태는 복구 후보가 아니다).
pub fn inspect_recovery(store: &AutosaveStore) -> Option<Snapshot> {
    if !store.exists() {
        return None;
    }
    store.read()
}

/// ④ 복구/폐기 판정 + 삭제 조건 ③.
///
/// 후보가 없으면 프롬프트를 **묻지 않는다**(불필요한 대화상자 금지).
pub fn resolve_recovery(
    store: &AutosaveStore,
    candidate: Option<Snapshot>,
    prompt: &dyn RecoveryPrompt,
    locale: Locale,
) -> RecoveryOutcome {
    let Some(snapshot) = candidate else {
        return RecoveryOutcome {
            recovered: None,
            notice: None,
        };
    };

    match prompt.ask(&snapshot, locale) {
        RecoveryChoice::Recover => RecoveryOutcome {
            recovered: Some(snapshot),
            notice: Some(i18n::tr(&locale, KEY_NOTICE_RECOVERED)),
        },
        RecoveryChoice::Discard => {
            // Why: 폐기는 "다시 묻지 않는다"는 뜻이다 — 스냅샷을 지우지 않으면 매 실행마다
            //      같은 대화상자가 떠 사용자가 무한히 같은 선택을 반복하게 된다.
            let key = match delete_snapshot_on(store, SnapshotDeleteTrigger::DiscardRecovery) {
                Ok(()) => KEY_NOTICE_DISCARDED,
                Err(_) => KEY_NOTICE_DISCARD_FAILED,
            };
            RecoveryOutcome {
                recovered: None,
                notice: Some(i18n::tr(&locale, key)),
            }
        }
        RecoveryChoice::Defer => RecoveryOutcome {
            recovered: None,
            notice: Some(i18n::tr(&locale, KEY_NOTICE_DEFERRED)),
        },
    }
}

/// ⑤ 문서 결정 — 우선순위: 복구본 > CLI 인자 문서 > 시작 문서(개발 문서 → 임베디드 기본).
///
/// Why 이 순서인가: 강제 종료로 잃을 뻔한 작업이 가장 우선이고(ADR-S7 §2.5), 사용자가
/// 파일 연결로 명시 지정한 문서가 그 다음이다. 기본 문서는 **아무것도 지정되지 않았을 때**의 값이다.
pub fn decide_document(
    recovered: Option<Snapshot>,
    initial_file: Option<&Path>,
) -> StartupDocument {
    match recovered {
        Some(snapshot) => StartupDocument::Recovered {
            source: normalize_start_source(&snapshot.source),
            // Why: `original_path()` 는 `meta_intact == false` 일 때 `None` 이다 —
            //      깨진 메타의 경로로 저장되면 다른 파일을 덮어쓸 수 있다.
            original_path: snapshot.original_path().map(Path::to_path_buf),
        },
        None => match initial_file.and_then(read_initial_document) {
            Some((source, path)) => StartupDocument::Opened { source, path },
            None => {
                let (source, dev_doc_missing) = load_start_document();
                StartupDocument::Fresh {
                    source,
                    dev_doc_missing,
                }
            }
        },
    }
}

/// CLI 인자로 지정된 문서를 읽는다 — 실패하면 `None`(표면이 알림으로 보고한다).
fn read_initial_document(path: &Path) -> Option<(String, PathBuf)> {
    std::fs::read_to_string(path)
        .ok()
        .map(|text| (normalize_start_source(&text), path.to_path_buf()))
}

/// 리포 로컬 문서를 **개발 빌드에서만** 읽는다 — 릴리스는 항상 `None`.
#[cfg(debug_assertions)]
fn read_dev_repo_document() -> Option<String> {
    std::fs::read_to_string(START_DOC_PATH).ok()
}

/// 릴리스 빌드는 리포 경로를 시도하지 않는다(설치 환경의 CWD 는 리포가 아니다).
#[cfg(not(debug_assertions))]
fn read_dev_repo_document() -> Option<String> {
    None
}

/// 시작 문서 로드 — 개발용 리포 문서 우선, 없으면 임베디드 기본 문서.
///
/// 반환 플래그는 "**개발 문서를 시도했는데 실패했는지**" 다. 릴리스 빌드는 시도 자체를
/// 하지 않으므로 항상 `false` → 폴백 알림이 뜨지 않는다.
pub fn load_start_document() -> (String, bool) {
    match read_dev_repo_document() {
        Some(text) => (normalize_start_source(&text), false),
        None => (normalize_start_source(FALLBACK_DOC), cfg!(debug_assertions)),
    }
}

/// 개행 정규화 — 파일 열기와 **같은 코어 규칙**을 쓴다(중복 구현 금지, S7-3a).
pub fn normalize_start_source(input: &str) -> String {
    pgml::format::normalize_newlines(input)
}

/// ①~⑤ 실행 결과 — `main.rs` 가 ⑥(핸들러 등록)을 이어서 수행한다.
pub struct StartupOutcome {
    /// 해석된 경로 집합(S7-5a 설정 배선이 재사용한다).
    pub paths: PgmlPaths,
    /// 로드된 사용자 설정.
    pub prefs: Preferences,
    /// 표면 라벨 — 로케일 카탈로그에서 채운 값 (S8-3, ADR-S8 §2.2).
    pub strings: crate::Strings,
    /// 구 경로 마이그레이션 결과(표면 토스트 판정용).
    pub migration: MigrationOutcome,
    /// 자동 저장 저장소 — 핸들러가 저장 성공 시 스냅샷 삭제(조건 ①)에 쓴다.
    pub store: AutosaveStore,
    /// 결정된 시작 문서.
    pub document: StartupDocument,
    /// 사용자에게 보여줄 알림(우선순위 순). 토스트는 단일 슬롯이므로 앞의 1건만 표시한다.
    pub notices: Vec<String>,
}

/// 시작 시퀀스 ①~⑤를 초기 문서 없이 실행한다(기존 호출부 호환).
pub fn prepare_startup(prompt: &dyn RecoveryPrompt) -> StartupOutcome {
    prepare_startup_with(prompt, None)
}

/// 시작 시퀀스 ①~⑤를 순서대로 실행한다 — `initial_file` 은 CLI 인자로 지정된 문서.
pub fn prepare_startup_with(
    prompt: &dyn RecoveryPrompt,
    initial_file: Option<&Path>,
) -> StartupOutcome {
    let paths = resolve_paths(); // ①
    let loaded = load_configuration(&paths); // ②
    // ②-b 로케일 로드 — ADR-S8 §2.2 가 고정한 단일 삽입 지점(이 함수 안 1곳).
    let locale = loaded.prefs.language;
    let (strings, locale_outcome) = crate::i18n::load_strings(&locale);
    let store = AutosaveStore::from_paths(&paths);
    let candidate = inspect_recovery(&store); // ③
    let recovery = resolve_recovery(&store, candidate, prompt, locale); // ④
    let document = decide_document(recovery.recovered, initial_file); // ⑤

    let mut notices = Vec::new();
    // Why 최우선인가: 로케일 폴백은 "라벨이 기본 문구로 보인다"는 사실을 가장 먼저 알려야 한다.
    if let crate::i18n::LoadOutcome::Fallback(reason) = locale_outcome {
        notices.push(reason);
    }
    if let Some(notice) = recovery.notice {
        notices.push(notice);
    }
    if let MigrationOutcome::Failed(reason) = &loaded.migration {
        // i18n:S8 — 마이그레이션 결과 토스트 (S8-4)
        notices.push(i18n::tr_fmt(
            &locale,
            KEY_NOTICE_MIGRATION_FAILED,
            &[("error", reason.clone())],
        ));
    }
    if matches!(
        &document,
        StartupDocument::Fresh {
            dev_doc_missing: true,
            ..
        }
    ) {
        notices.push(i18n::tr(&locale, KEY_NOTICE_START_FALLBACK));
    }
    // Why 이 알림인가: 사용자가 파일 연결로 지정한 문서를 열지 못한 경우다 — 조용히 기본
    // 문서로 떨어지면 "왜 다른 문서가 열렸는지" 알 수 없다.
    if initial_file.is_some() && matches!(&document, StartupDocument::Fresh { .. }) {
        notices.push(i18n::tr(&locale, KEY_NOTICE_OPEN_FAILED));
    }

    StartupOutcome {
        paths,
        prefs: loaded.prefs,
        strings,
        migration: loaded.migration,
        store,
        document,
        notices,
    }
}

/// ⑥ 문서 상태 반영 — 표시명·저장 경로·dirty 를 UI 와 핸들러에 설치한다.
///
/// 파일 쓰기는 **하지 않는다**. 복구 시에도 `document_path` 만 기억하고, 저장은 사용자가
/// 명시적으로 할 때까지 미룬다(ADR-S7 §2.5).
pub fn apply_document_state(ui: &MainWindow, handlers: &EditorHandlers, view: &DocumentView) {
    ui.set_file_name(view.file_name.clone().into());
    handlers.apply_startup_state(view.document_path.clone(), view.is_dirty);
}

/// 복구 프롬프트 문구에 넣을 원본 표기 — 경로가 없으면 "이름 없는 문서".
pub fn origin_label(snapshot: &Snapshot, locale: Locale) -> String {
    match snapshot.original_path() {
        Some(path) => path.display().to_string(),
        None => i18n::tr(&locale, KEY_NOTICE_ORIGIN_UNKNOWN),
    }
}

fn split_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text.split('\n').map(|s| s.to_string()).collect();
    // Why: 완전 빈 문서("")도 편집 가능한 1줄이어야 커서가 놓인다(기존 시작 경로와 동일 규칙).
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn file_name_of(path: &Path) -> Option<&str> {
    path.file_name().and_then(|f| f.to_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::autosave::SessionMeta;
    use std::cell::Cell;
    use std::fs;

    /// 고정 선택을 돌려주는 테스트 더블.
    struct FixedPrompt(RecoveryChoice);

    impl RecoveryPrompt for FixedPrompt {
        fn ask(&self, _snapshot: &Snapshot, _locale: Locale) -> RecoveryChoice {
            self.0
        }
    }

    /// 테스트가 기대하는 한국어 문구 — 카탈로그에서 해석해 단일 출처를 유지한다.
    fn ko(key: &str) -> String {
        i18n::tr(&Locale::Ko, key)
    }

    /// 호출 여부를 기록하는 더블 — "후보 없으면 프롬프트 금지" 검증용.
    struct CountingPrompt {
        choice: RecoveryChoice,
        calls: Cell<usize>,
    }

    impl RecoveryPrompt for CountingPrompt {
        fn ask(&self, _snapshot: &Snapshot, _locale: Locale) -> RecoveryChoice {
            self.calls.set(self.calls.get() + 1);
            self.choice
        }
    }

    /// 전역 규칙상 테스트 산출물은 `.local_data` 아래에만 만든다.
    struct TempStore {
        root: PathBuf,
        store: AutosaveStore,
    }

    impl TempStore {
        fn new(label: &str) -> Self {
            let root = PathBuf::from(crate::paths::LEGACY_DATA_DIR)
                .join("s7_tests")
                .join(format!("startup_{}_{}", label, std::process::id()));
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

    fn snapshot_of(source: &str, original_path: Option<&str>) -> Snapshot {
        Snapshot {
            source: source.to_string(),
            meta: SessionMeta {
                original_path: original_path.map(|p| p.to_string()),
                snapshot_at_ms: 1_000,
            },
            meta_intact: true,
        }
    }

    // ── ③ 스냅샷 존재 검사 ──────────────────────────────────────

    #[test]
    fn inspect_recovery_returns_none_without_snapshot() {
        let t = TempStore::new("empty");
        assert_eq!(inspect_recovery(&t.store), None);
    }

    #[test]
    fn inspect_recovery_returns_written_snapshot() {
        let t = TempStore::new("written");
        t.store
            .write("본문", Some(Path::new("/docs/a.pgml")), 10)
            .unwrap();
        let snapshot = inspect_recovery(&t.store).expect("복구 후보");
        assert_eq!(snapshot.source, "본문");
    }

    // ── ④ 복구/폐기 판정 ────────────────────────────────────────

    #[test]
    fn no_candidate_does_not_prompt() {
        let t = TempStore::new("no_prompt");
        let prompt = CountingPrompt {
            choice: RecoveryChoice::Recover,
            calls: Cell::new(0),
        };
        let outcome = resolve_recovery(&t.store, None, &prompt, Locale::Ko);
        assert_eq!(outcome.recovered, None);
        assert_eq!(outcome.notice, None);
        assert_eq!(prompt.calls.get(), 0, "후보가 없으면 프롬프트 금지");
    }

    #[test]
    fn recover_adopts_snapshot_and_keeps_files() {
        let t = TempStore::new("recover");
        t.store
            .write("본문", Some(Path::new("/docs/a.pgml")), 10)
            .unwrap();

        let outcome = resolve_recovery(
            &t.store,
            inspect_recovery(&t.store),
            &FixedPrompt(RecoveryChoice::Recover),
            Locale::Ko,
        );

        assert!(
            outcome.recovered.is_some(),
            "복구 선택은 스냅샷을 채택해야 한다"
        );
        assert_eq!(
            outcome.notice.as_deref(),
            Some(ko(KEY_NOTICE_RECOVERED).as_str())
        );
        assert!(t.store.exists(), "복구 선택은 스냅샷을 지우지 않는다");
    }

    #[test]
    fn discard_deletes_snapshot() {
        let t = TempStore::new("discard");
        t.store
            .write("본문", Some(Path::new("/docs/a.pgml")), 10)
            .unwrap();

        let outcome = resolve_recovery(
            &t.store,
            inspect_recovery(&t.store),
            &FixedPrompt(RecoveryChoice::Discard),
            Locale::Ko,
        );

        assert_eq!(outcome.recovered, None);
        assert_eq!(
            outcome.notice.as_deref(),
            Some(ko(KEY_NOTICE_DISCARDED).as_str())
        );
        assert!(!t.store.exists(), "삭제 조건 ③ — 폐기 시 본문 삭제");
        assert!(
            !t.store.meta_path().exists(),
            "삭제 조건 ③ — 폐기 시 메타 삭제"
        );
        assert_eq!(t.store.read(), None, "삭제 후 복구 후보가 없어야 한다");
    }

    #[test]
    fn defer_keeps_snapshot_and_adopts_nothing() {
        let t = TempStore::new("defer");
        t.store.write("본문", None, 10).unwrap();

        let outcome = resolve_recovery(
            &t.store,
            inspect_recovery(&t.store),
            &FixedPrompt(RecoveryChoice::Defer),
            Locale::Ko,
        );

        assert_eq!(outcome.recovered, None);
        assert_eq!(
            outcome.notice.as_deref(),
            Some(ko(KEY_NOTICE_DEFERRED).as_str())
        );
        assert!(t.store.exists(), "보류는 데이터를 지우지 않는다");
    }

    // ── ⑤ 문서 결정 ─────────────────────────────────────────────

    #[test]
    fn recovered_document_is_dirty_and_keeps_original_path() {
        let document = decide_document(Some(snapshot_of("본문", Some("/docs/a.pgml"))), None);
        let view = document.view();

        assert_eq!(view.text, "본문");
        assert_eq!(view.document_path, Some(PathBuf::from("/docs/a.pgml")));
        assert_eq!(view.file_name, "a.pgml");
        assert!(view.is_dirty, "복구본은 저장 유도를 위해 dirty 여야 한다");
    }

    #[test]
    fn recovered_document_without_meta_is_untitled() {
        // Why: 메타가 깨진 스냅샷은 본문만 신뢰한다 — 엉뚱한 경로로 저장 유도 금지.
        let document = decide_document(
            Some(Snapshot {
                source: "본문".to_string(),
                meta: SessionMeta::default(),
                meta_intact: false,
            }),
            None,
        );
        let view = document.view();

        assert_eq!(view.file_name, UNTITLED_NAME);
        assert_eq!(view.document_path, None);
        assert!(view.is_dirty);
    }

    #[test]
    fn recovered_document_normalizes_crlf() {
        let document = decide_document(Some(snapshot_of("a\r\nb\rc", None)), None);
        assert_eq!(document.source(), "a\nb\nc");
        assert_eq!(document.view().lines, vec!["a", "b", "c"]);
    }

    #[test]
    fn fresh_document_is_clean_and_untitled() {
        let document = decide_document(None, None);
        let view = document.view();

        assert_eq!(view.file_name, UNTITLED_NAME);
        assert_eq!(view.document_path, None);
        assert!(!view.is_dirty, "새 시작 문서는 dirty 가 아니다");
        assert!(!view.lines.is_empty(), "빈 문서도 1줄은 있어야 한다");
    }

    #[test]
    fn empty_source_view_has_single_empty_line() {
        let document = StartupDocument::Fresh {
            source: String::new(),
            dev_doc_missing: false,
        };
        assert_eq!(document.view().lines, vec![String::new()]);
    }

    #[test]
    fn origin_label_falls_back_to_placeholder() {
        assert_eq!(
            origin_label(&snapshot_of("본문", Some("/docs/a.pgml")), Locale::Ko),
            "/docs/a.pgml"
        );
        assert_eq!(
            origin_label(&snapshot_of("본문", None), Locale::Ko),
            "이름 없는 문서"
        );
        assert_eq!(
            origin_label(&snapshot_of("본문", None), Locale::En),
            "Unnamed document",
            "원본 표기 폴백도 로케일을 따라야 한다(S8-4)"
        );
    }

    // ── CLI 인자 문서(P0-1) ─────────────────────────────────────

    #[test]
    fn cli_file_is_opened_with_its_path() {
        let root = PathBuf::from(crate::paths::LEGACY_DATA_DIR)
            .join("s7_tests")
            .join(format!("startup_cli_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("mkdir");
        let file = root.join("cli.pgml");
        fs::write(&file, "[H1]제목\r\n본문").expect("write");

        let document = decide_document(None, Some(&file));
        let view = document.view();

        assert_eq!(view.file_name, "cli.pgml");
        assert_eq!(view.document_path.as_deref(), Some(file.as_path()));
        assert_eq!(
            view.text, "[H1]제목\n본문",
            "개행 정규화는 파일 열기와 같은 규칙이어야 한다"
        );
        assert!(!view.is_dirty, "방금 연 문서는 저장을 유도하지 않는다");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn unreadable_cli_file_falls_back_to_start_document() {
        // Why: 없는 파일로 새 문서를 만들면 사용자는 "빈 문서를 저장해 원본을 덮는" 사고를 낸다.
        let missing = Path::new(".local_data/s7_tests/definitely_missing.pgml");
        let document = decide_document(None, Some(missing));
        assert!(
            matches!(document, StartupDocument::Fresh { .. }),
            "열지 못한 인자는 시작 문서로 떨어져야 한다"
        );
    }

    #[test]
    fn recovery_wins_over_cli_file() {
        // Why: 강제 종료로 잃을 뻔한 작업이 파일 연결 인자보다 우선한다(ADR-S7 §2.5).
        let document = decide_document(
            Some(snapshot_of("복구본", None)),
            Some(Path::new("/docs/a.pgml")),
        );
        assert!(
            matches!(document, StartupDocument::Recovered { .. }),
            "복구본이 CLI 인자보다 우선한다"
        );
    }

    // ── 배포 시작 문서 정책(P0-2) ────────────────────────────────

    #[test]
    fn repo_document_is_not_a_release_default() {
        let (source, _) = load_start_document();
        assert!(!source.is_empty(), "시작 문서는 항상 비어 있지 않다");
        if !cfg!(debug_assertions) {
            // Why: 릴리스에서 리포 상대 경로를 시도하면 매 실행마다 폴백 알림이 뜬다.
            assert_eq!(
                source,
                normalize_start_source(FALLBACK_DOC),
                "릴리스 시작 문서는 임베디드 기본 문서다"
            );
        }
    }
}
