//! UI 콜백 핸들러 — [`EditorHandlers`]가 모든 공유 상태를 소유한다.
//!
//! # 모듈 구조
//!
//! - [`mod@edit`] — 라인 편집/스타일 적용 핸들러
//! - [`mod@file`] — 파일 저장/열기/내보내기 핸들러
//! - [`mod@format`] — 포맷(정규화) 명령 핸들러
//! - [`mod@table`] — 테이블 편집 핸들러

pub mod edit;
pub mod file;
pub mod format;
pub mod history;
pub mod search;
pub mod table;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak as RcWeak};
use std::time::Duration;

use crate::autosave::{
    AutosaveSchedule, AutosaveStore, SnapshotDeleteTrigger, delete_snapshot_on, now_ms,
};
use crate::handlers::history::History;
use crate::i18n::{self, Locale};
use crate::paths::PgmlPaths;
use crate::process_line::ProcessedLine;
use crate::recent::RecentStore;
use crate::ui_renderer::UIRenderer;
use pgml::parse_pgml;
use slint::{ComponentHandle, Model, ModelRc, VecModel, Weak};

use crate::{LineData, MainWindow, editor_adapter};

/// 입력 정지 후 재파싱까지의 임계(ms) — Sprint 4 S4-3 / 결정 기록 D6=A.
pub(crate) const DEBOUNCE_MS: u64 = 150;

/// 디바운스 병합 코어.
///
/// Why: 타이머 없이 "연속 요청 → 1회 실행" 규칙만 분리해 두면 UI/GUI 없이 단위 테스트로
/// 불변식을 고정할 수 있다. 실제 타이머 재시작은 [`EditorHandlers::request_refresh`]가 담당한다.
#[derive(Default)]
pub(crate) struct DebounceState {
    pending: Cell<bool>,
}

impl DebounceState {
    /// 갱신을 예약한다. 연속 호출은 하나로 병합된다(마지막 호출 기준으로 타이머만 재시작).
    pub(crate) fn request(&self) {
        self.pending.set(true);
    }

    /// 예약을 소비한다. `true`면 실제 갱신을 실행해야 한다.
    pub(crate) fn take(&self) -> bool {
        self.pending.replace(false)
    }
}

/// 렌더 결과 캐시 — `raw_lines` 세대(`version`)가 일치할 때만 재사용한다 (S4-4/D7).
pub(crate) struct RenderCache {
    pub(crate) version: u64,
    pub(crate) rendered: Rc<Vec<ProcessedLine>>,
}

/// 캐시 재사용 판정 — 버전이 일치할 때만 히트. (S4-4 계약의 단일 판정식)
pub(crate) fn should_reuse_cache(cache_version: Option<u64>, raw_version: u64) -> bool {
    matches!(cache_version, Some(v) if v == raw_version)
}

/// Explorer 패널의 경로 표기 — 저장된 적 없는 신규 문서는 안내 문구를 쓴다.
///
/// Why 순수 함수인가: 표기 규칙을 GUI 없이 단위 테스트로 고정한다(S8-2).
/// Why 로케일을 인자로 받는가: 정적 함수라 `self` 가 없다 — 하드코딩 문구를 남기지 않는다(S8-4).
pub(crate) fn document_path_label(path: Option<&PathBuf>, locale: Locale) -> String {
    match path {
        Some(p) => p.display().to_string(),
        None => i18n::tr(&locale, "explorer.untitled_path"),
    }
}

/// 에디터의 모든 UI 콜백과 공유 상태를 관리한다.
pub struct EditorHandlers {
    pub(crate) ui: Weak<MainWindow>,
    pub(crate) raw_lines: Rc<RefCell<Vec<String>>>,
    pub(crate) lines_model: Rc<VecModel<LineData>>,
    pub(crate) is_dirty: Rc<RefCell<bool>>,
    /// 마지막으로 표시한 파싱 오류 — 동일 메시지 반복 표시 억제용 (Sprint 1 T8).
    pub(crate) last_parse_error: Rc<RefCell<Option<String>>>,
    /// 현재 문서가 실제로 저장될 절대 경로. `None`이면 아직 저장된 적 없는 신규 문서.
    /// Why: `file-name`(표시명)과 분리해 원본 경로에 정확히 저장한다 (WS1, fs-save-path-001).
    pub(crate) document_path: Rc<RefCell<Option<PathBuf>>>,
    /// 디바운스 타이머 — 편집 입력 정지 후 1회만 재파싱한다 (S4-3).
    pub(crate) refresh_timer: slint::Timer,
    /// 요청 병합 상태 (S4-3/D6).
    pub(crate) refresh_debounce: DebounceState,
    /// 타이머 콜백에서 자기 자신을 되살리기 위한 약참조 (S4-3).
    pub(crate) self_weak: RefCell<RcWeak<EditorHandlers>>,
    /// raw_lines 변경 세대 — 모든 변경점에서 1 증가한다 (S4-4).
    pub(crate) raw_version: Cell<u64>,
    /// 마지막 파싱·렌더 결과 캐시 (S4-4).
    pub(crate) render_cache: RefCell<Option<RenderCache>>,
    /// Undo/Redo 스냅샷 이력 (S4-5).
    pub(crate) history: RefCell<History>,
    /// 자동 저장 스냅샷 저장소 — 저장 성공(①)·신규 문서(②) 삭제 조건이 사용한다 (S7-4b).
    pub(crate) autosave: Rc<AutosaveStore>,
    /// 스냅샷 스케줄 상태 — 편집 시각·기록 시각만 보관한다 (S7-4c).
    pub(crate) autosave_schedule: RefCell<AutosaveSchedule>,
    /// 스냅샷 타이머 — 디바운스 통과 후 idle 만큼 기다렸다가 1회 tick 한다 (S7-4c).
    pub(crate) autosave_timer: slint::Timer,
    /// 최근 문서 저장소 — 열기/저장 성공 시 기록하고 패널 목록의 정본이 된다 (S8-1).
    pub(crate) recent: Rc<RecentStore>,
    /// 표면 로케일 — Rust 가 만드는 토스트·대화상자 문구의 정본 (S8-4).
    pub(crate) locale: Cell<Locale>,
    /// 캔버스 본문 열 폭(px). `0.0` = 아직 모름 — 그동안은 종전 문자 셀 예산을 쓴다.
    /// Why 상태로 들고 있는가: 래핑 예산을 폭에서 파생하려면 렌더 경로가 폭을 알아야 하는데,
    ///      Slint 레이아웃 값은 콜백으로만 들어온다(리사이즈 통지 → 여기 저장 → refresh_model).
    pub(crate) content_width_px: Cell<f32>,
}

impl EditorHandlers {
    /// 새 핸들러를 생성하고 초기 데이터를 로드한다.
    ///
    /// Why 프로세스 환경에서 경로를 해석하는가: 스냅샷 삭제는 저장 성공 시에만 발화하므로
    /// 경로 해석 자체는 부수효과가 없다. 앱 시작 경로는 [`Self::with_autosave()`] 로 저장소를
    /// 명시 주입해 시작 시퀀스(ADR-S7 §2.5)가 해석한 경로와 어긋나지 않게 한다.
    pub fn new(ui: &MainWindow, initial_lines: Vec<String>) -> Rc<Self> {
        Self::with_autosave(
            ui,
            initial_lines,
            AutosaveStore::from_paths(&PgmlPaths::from_env()),
        )
    }

    /// 자동 저장 저장소를 명시해 핸들러를 생성한다 (S7-4b 시작 시퀀스 ⑥).
    ///
    /// Why 최근 저장소를 여기서 파생하는가: 시작 시퀀스 밖 경로(테스트·구 호출부)에서도
    /// [`PgmlPaths`] 규칙을 그대로 쓰면 목록 경로가 갈라지지 않는다. 앱은 [`Self::with_stores`] 를 쓴다.
    pub fn with_autosave(
        ui: &MainWindow,
        initial_lines: Vec<String>,
        autosave: AutosaveStore,
    ) -> Rc<Self> {
        Self::with_stores(
            ui,
            initial_lines,
            autosave,
            RecentStore::from_paths(&PgmlPaths::from_env()),
        )
    }

    /// 자동 저장·최근 문서 저장소를 함께 주입해 핸들러를 생성한다 (시작 시퀀스 ⑥ · S8-1).
    pub fn with_stores(
        ui: &MainWindow,
        initial_lines: Vec<String>,
        autosave: AutosaveStore,
        recent: RecentStore,
    ) -> Rc<Self> {
        let lines_model = Rc::new(VecModel::from(Vec::<LineData>::new()));
        let history = RefCell::new(History::new(initial_lines.clone()));
        let this = Rc::new(Self {
            ui: ui.as_weak(),
            raw_lines: Rc::new(RefCell::new(initial_lines)),
            lines_model,
            is_dirty: Rc::new(RefCell::new(false)),
            last_parse_error: Rc::new(RefCell::new(None)),
            document_path: Rc::new(RefCell::new(None)),
            refresh_timer: slint::Timer::default(),
            refresh_debounce: DebounceState::default(),
            self_weak: RefCell::new(RcWeak::new()),
            raw_version: Cell::new(0),
            render_cache: RefCell::new(None),
            history,
            autosave: Rc::new(autosave),
            autosave_schedule: RefCell::new(AutosaveSchedule::default()),
            autosave_timer: slint::Timer::default(),
            recent: Rc::new(recent),
            // Why 기본 ko 인가: 설정 로드 전(테스트·최소 경로)에도 빈 라벨이 아니어야 한다.
            locale: Cell::new(Locale::Ko),
            // 0.0 = 폭 미통지. 첫 리사이즈/초기 통지에서 채워진다.
            content_width_px: Cell::new(0.0),
        });
        // Why: 타이머 콜백은 'static 이어야 하므로 생성 직후 자기 약참조를 주입한다.
        *this.self_weak.borrow_mut() = Rc::downgrade(&this);

        // 초기 렌더링 (즉시 — 동기 경로 유지)
        this.refresh_model();
        ui.set_document_lines(ModelRc::from(this.lines_model.clone()));
        // Why 생성 시 1회: 패널이 첫 프레임부터 실제 목록을 보여야 한다(빈 목록 깜빡임 방지, S8-1).
        this.refresh_recent_ui();
        this.refresh_explorer_ui();

        this
    }

    /// 최근 문서 목록을 저장소에서 다시 읽어 UI 모델로 배포한다 (S8-1).
    ///
    /// Why 매번 디스크를 읽는가: 목록의 정본은 저장 파일이고 이 앱은 목록을 편집하지 않는다
    /// (열기·저장 시 기록만). 메모리 캐시를 두면 파일과 어긋난 목록을 보여줄 수 있다.
    pub(crate) fn refresh_recent_ui(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let entries = self.recent.load();
            ui.set_recent_items(editor_adapter::recent_entries_to_model(&entries));
        }
    }

    /// Explorer 패널의 현재 문서 정보를 배포한다 (S8-2).
    ///
    /// Why 편집 상태를 별도 속성으로 미는가: `is_dirty` 는 핸들러 내부 상태라 Slint 가 직접
    /// 볼 수 없다. 갱신 지점을 이 함수 1곳으로 모아 dirty 쓰기 지점마다 배선을 복제하지 않는다.
    pub(crate) fn refresh_explorer_ui(&self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_document_path_text(
                document_path_label(self.document_path.borrow().as_ref(), self.locale.get()).into(),
            );
            ui.set_document_dirty(*self.is_dirty.borrow());
        }
    }

    /// 표면 로케일을 교체한다 — 시작 시퀀스 ②와 설정 재로드가 호출한다 (S8-4).
    pub fn set_locale(&self, locale: Locale) {
        self.locale.set(locale);
    }

    /// 현재 로케일로 키를 조회한다 (Rust 동적 문자열 단일 진입점).
    pub(crate) fn tr(&self, key: &str) -> String {
        i18n::tr(&self.locale.get(), key)
    }

    /// 현재 로케일로 키를 조회하고 `{이름}` 자리표시자를 치환한다.
    pub(crate) fn tr_fmt(&self, key: &str, args: &[(&str, String)]) -> String {
        i18n::tr_fmt(&self.locale.get(), key, args)
    }

    /// 본문 열 폭 통지 — 폭이 유의미하게 바뀌면 래핑 예산을 다시 계산한다.
    ///
    /// Why 임계값(8px)인가: 리사이즈 중 매 픽셀마다 전체 모델을 재구축하면 스크롤·입력이
    ///      끊긴다. 8px 는 1 문자 셀과 같아, 예산이 실제로 달라질 수 있는 최소 단위다.
    pub(crate) fn handle_canvas_width_changed(&self, width_px: f32) {
        let prev = self.content_width_px.get();
        if prev > 0.0 && (width_px - prev).abs() < 8.0 {
            return;
        }
        self.content_width_px.set(width_px);
        self.refresh_model();
    }

    /// raw_lines를 다시 파싱하고 Slint 모델을 갱신한다.
    pub(crate) fn refresh_model(&self) {
        let raw_lines = self.raw_lines.borrow();
        let rich_lines = self.rendered_lines(&raw_lines);

        // Why 폭을 넘기나: 좁은 열에서 80셀 예산 행이 컨테이너를 넘어 이웃 행·구분선 위로
        //      칠해졌다. 폭을 알면 예산을 그 폭에 맞춘다(모르면 종전 예산 — 회귀 0).
        let width_px = self.content_width_px.get();
        let new_model = editor_adapter::document_to_line_model_with_width(
            &raw_lines,
            &rich_lines,
            (width_px > 0.0).then_some(width_px),
        );
        let new_len = new_model.row_count();
        let current_len = self.lines_model.row_count();

        for i in 0..new_len {
            let new_data = new_model.row_data(i).unwrap_or_default();
            if i < current_len {
                self.lines_model.set_row_data(i, new_data);
            } else {
                self.lines_model.push(new_data);
            }
        }

        while self.lines_model.row_count() > new_len {
            self.lines_model.remove(self.lines_model.row_count() - 1);
        }

        if let Some(handle) = self.ui.upgrade() {
            handle.set_total_lines(raw_lines.len() as i32);
        }
        // Why 버퍼 동기화를 여기서 하지 않는가: 이 함수는 **타이핑 디바운스** 경로에서도 불린다.
        //      한글 IME 조합 중에는 조합 문자열이 UI 버퍼에만 있어 raw_lines 와 잠시 다르므로,
        //      디바운스 갱신이 버퍼를 덮으면 조합이 깨진다. 명시적 프로그램 편집 경로만
        //      [`Self::sync_active_line_buffer()`] 를 직접 호출한다.
    }

    /// 포커스된 라인 편집 버퍼(`active-line-text`)를 현재 원문과 일치시킨다.
    ///
    /// Why 별도 함수인가: `refresh_model()` 은 디바운스(타이핑) 경로에서도 호출된다. 그 경로에서
    ///      버퍼를 덮으면 한글 조합이 중단된다. **프로그램이 원문을 바꾼 경로**(태그 적용·Undo·
    ///      포맷·치환·분할/병합·들여쓰기)에서만 호출해 화면을 즉시 동기화한다.
    pub(crate) fn sync_active_line_buffer(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let cur = (ui.get_current_line() - 1).max(0) as usize;
        // Why 인덱스 대조인가: 표/코드 등 포커스 대상이 편집 버퍼가 아닌 라인도 있다.
        if ui.get_active_line_idx() != cur as i32 {
            return;
        }
        let Some(line) = self.raw_lines.borrow().get(cur).cloned() else {
            return;
        };
        if ui.get_active_line_text() != line {
            ui.set_active_line_text(line.into());
        }
    }

    /// 파싱 오류를 토스트로 표시한다. 동일 메시지 반복은 억제한다.
    pub(crate) fn notify_parse_error(&self, message: &str) {
        let mut last = self.last_parse_error.borrow_mut();
        if last.as_deref() == Some(message) {
            return; // Why: 입력마다 호출되는 refresh_model의 토스트 스팸 방지
        }
        *last = Some(message.to_string());
        drop(last);
        if let Some(ui) = self.ui.upgrade() {
            ui.set_toast_message(
                self.tr_fmt("toast.parse_error", &[("error", message.to_string())])
                    .into(),
            );
            ui.set_show_toast(true);
        }
    }

    /// 파싱이 정상화되면 오류 억제 상태를 해제한다.
    pub(crate) fn clear_parse_error(&self) {
        *self.last_parse_error.borrow_mut() = None;
    }

    /// 토스트 메시지를 표시한다 (핸들러 공용).
    pub(crate) fn toast(&self, message: impl Into<String>) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_toast_message(message.into().into());
            ui.set_show_toast(true);
        }
    }

    /// 편집 후 상태를 이력에 적재한다 — 6계열 편집 진입점이 호출한다 (S4-5/D3).
    ///
    /// `line` 은 병합 판정용 힌트다. 표 편집·치환처럼 라인 단위가 아니면 `None`(병합 금지).
    pub(crate) fn push_history(&self, line: Option<usize>) {
        let snapshot = self.raw_lines.borrow().clone();
        self.history.borrow_mut().push(snapshot, line);
    }

    /// 다음 매치를 찾는다 (S4-6/D8=A — 대상은 `raw_lines` 원문).
    ///
    /// 반환값은 `(line, byte_start, byte_end)` 이며 모든 오프셋은 char boundary 이다.
    pub(crate) fn find_next(
        &self,
        query: &str,
        from: Option<(usize, usize)>,
    ) -> Option<(usize, usize, usize)> {
        let lines = self.raw_lines.borrow();
        search::find_from(&lines, query, from).map(|m| (m.line, m.start, m.end))
    }

    /// 첫 매치를 치환한다. 치환은 이력 1스텝으로 기록된다 (D3-6).
    pub(crate) fn replace_current(&self, query: &str, replacement: &str) -> bool {
        let target = search::find_from(&self.raw_lines.borrow(), query, None);
        let Some(m) = target else {
            return false;
        };
        let applied = match self.raw_lines.borrow_mut().get_mut(m.line) {
            Some(line) => search::replace_at(line, m, replacement),
            None => false,
        };
        if !applied {
            return false;
        }
        *self.is_dirty.borrow_mut() = true;
        self.push_history(None);
        self.bump_version();
        self.sync_document();
        // Why 동기 갱신: 치환은 활성 라인 원문도 바꾼다 — 편집 버퍼(active-line-text)를
        //      디바운스 없이 맞춰야 화면에서 치환 결과가 즉시 보인다.
        self.refresh_model();
        self.sync_active_line_buffer();
        true
    }

    /// 모든 매치를 치환하고 개수를 반환한다. 모두 바꾸기는 Undo 1스텝이다 (S4-6).
    pub(crate) fn replace_all(&self, query: &str, replacement: &str) -> usize {
        let count = search::replace_all(&mut self.raw_lines.borrow_mut(), query, replacement);
        if count == 0 {
            return 0;
        }
        *self.is_dirty.borrow_mut() = true;
        self.push_history(None);
        self.bump_version();
        self.sync_document();
        // Why 동기 갱신: 활성 라인 포함 모든 라인의 치환 결과를 즉시 반영한다.
        self.refresh_model();
        self.sync_active_line_buffer();
        count
    }

    /// 문서를 새로 열거나 만들 때 이력을 초기화한다.
    pub(crate) fn reset_history(&self) {
        let snapshot = self.raw_lines.borrow().clone();
        self.history.borrow_mut().reset(snapshot);
    }

    /// 시작 시퀀스가 결정한 문서 상태를 반영한다 (S7-4b — 시작 시퀀스 ⑥).
    ///
    /// Why `is_dirty` 를 인자로 받는가: 복구본은 저장 전까지 원본 파일과 다르므로 저장을
    /// 유도해야 하고, 일반 시작은 dirty 가 아니다. 어느 경우에도 **파일 쓰기는 없다**
    /// (ADR-S7 §2.5 — 복구는 경로만 기억한다).
    pub fn apply_startup_state(&self, document_path: Option<PathBuf>, is_dirty: bool) {
        *self.document_path.borrow_mut() = document_path;
        *self.is_dirty.borrow_mut() = is_dirty;
        // Why: 시작 시점을 이력의 원점으로 삼는다 — 복구본을 Ctrl+Z 로 되감아 빈 문서가 되면 안 된다.
        self.reset_history();
        // Why: 시작 시점의 문서는 "이번 세션의 편집"이 아니다 — 이전 세션 시각 기록을 버린다.
        self.reset_autosave_schedule();
        // 복구본은 dirty 로 시작한다 — Explorer 표시도 시작 상태와 일치시킨다 (S8-2).
        self.refresh_explorer_ui();
    }

    /// 삭제 조건 ①(저장 성공)·②(신규 문서)의 진입점 (ADR-S7 §2.5).
    ///
    /// Why 실패를 삼키는가: 스냅샷 삭제 실패(권한 등)는 저장/문서 전환의 성공을 뒤집지 않는다.
    /// 지워지지 않은 스냅샷은 다음 실행에서 복구 후보로 남고, 사용자는 거기서 폐기를 고를 수 있다.
    pub(crate) fn delete_snapshot(&self, trigger: SnapshotDeleteTrigger) {
        let _ = delete_snapshot_on(&self.autosave, trigger);
    }

    // ── 자동 저장 스케줄 (S7-4c) ──────────────────────────────────

    /// 문서 교체(신규·열기·복구) 시 스케줄 시각 기록을 폐기한다.
    ///
    /// Why: 이전 문서의 스냅샷 시각이 남아 있으면 새 문서의 첫 스냅샷이 5초 스로틀에 걸린다.
    pub(crate) fn reset_autosave_schedule(&self) {
        self.autosave_schedule.borrow_mut().reset();
    }

    /// 편집 1건을 기록한다 — 편집 진입점 2곳(`sync_document`·`apply_history_state`)만 호출한다.
    pub(crate) fn note_edit(&self) {
        self.autosave_schedule.borrow_mut().note_edit(now_ms());
    }

    /// 스냅샷 tick 을 예약한다 — **디바운스 통과 후**에만 호출된다.
    ///
    /// Why 디바운스 재사용인가: 타이핑 중에는 150ms 디바운스 타이머만 재시작되고, 입력이
    /// 150ms 멈춘 시점에 이 함수가 2초 idle 타이머를 1회 예약한다. 키 입력마다 2초 타이머를
    /// 재시작하는 구현보다 타이머 조작이 적고, 계약 §2.5 의 "디바운스(150ms) 통과 후 2초 idle"
    /// 문구와 같은 순서가 된다.
    fn arm_autosave(&self) {
        let idle = self.autosave_schedule.borrow().policy().idle_ms;
        self.arm_autosave_after(idle);
    }

    /// 주어진 지연 뒤 tick 을 1회 예약한다(스로틀 재예약 경로가 공유한다).
    fn arm_autosave_after(&self, delay_ms: u64) {
        let weak = self.self_weak.borrow().clone();
        self.autosave_timer.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(delay_ms.max(1)),
            move || {
                if let Some(this) = weak.upgrade() {
                    this.run_autosave_tick();
                }
            },
        );
    }

    /// 스냅샷 tick — 순수 판정([`AutosaveSchedule::next_delay_ms`])의 결과만 실행한다.
    fn run_autosave_tick(&self) {
        let now = now_ms();
        let dirty = *self.is_dirty.borrow();
        // Why 지역 변수로 받는가: match 대상에서 임시 대여를 유지하면 write_snapshot 의
        //     `borrow_mut()` 과 충돌해 런타임 패닉이 된다.
        let delay = self.autosave_schedule.borrow().next_delay_ms(now, dirty);
        match delay {
            // dirty=false 이거나 편집 이력이 없으면 타이머를 끈다(불필요한 디스크 I/O 금지).
            None => {}
            Some(0) => self.write_snapshot(now),
            // Why 재예약 필수: 스로틀 미달로 건너뛰고 타이머를 끄면, 사용자가 그 시점에
            //     타이핑을 멈춘 경우 그 편집은 영영 스냅샷되지 않는다(강제 종료 시 소실).
            Some(remaining) => self.arm_autosave_after(remaining),
        }
    }

    /// 스냅샷을 원자적으로 기록하고 **성공 시에만** 시각을 남긴다 (ADR-S7 §2.5).
    ///
    /// Why 실패를 삼키는가: 자동 저장 실패가 편집을 막으면 안 된다. 다음 편집의 디바운스가
    /// tick 을 다시 예약하므로 재시도는 자연히 발생한다.
    fn write_snapshot(&self, now: u64) {
        let source = self.raw_lines.borrow().join("\n");
        let path = self.document_path.borrow().clone();
        if self.autosave.write(&source, path.as_deref(), now).is_ok() {
            self.autosave_schedule.borrow_mut().note_snapshot(now);
        }
    }

    /// Undo — 이전 상태로 복원한다 (D4=A: 복원 후 dirty 유지).
    pub(crate) fn undo(&self) {
        let restored = self.history.borrow_mut().undo();
        if let Some(lines) = restored {
            self.apply_history_state(lines);
        }
    }

    /// Redo — 다음 상태로 복원한다.
    pub(crate) fn redo(&self) {
        let restored = self.history.borrow_mut().redo();
        if let Some(lines) = restored {
            self.apply_history_state(lines);
        }
    }

    /// 이력 상태를 문서에 적용한다. 복원은 원자적 전체 교체 + 동기 갱신이다 (SDD §2.1).
    fn apply_history_state(&self, lines: Vec<String>) {
        let full = lines.join("\n");
        *self.raw_lines.borrow_mut() = lines;
        self.bump_version();
        *self.is_dirty.borrow_mut() = true;
        if let Some(ui) = self.ui.upgrade() {
            ui.set_document_text(full.into());
        }
        // Why: 복원 직후 화면은 즉시 반영되어야 한다 → 디바운스 대신 동기 경로 사용 (SDD §2.2).
        self.refresh_model();
        self.sync_active_line_buffer();
        // Why: Undo/Redo 는 디바운스를 우회하므로 편집 기록과 스냅샷 예약을 여기서 직접 남긴다 (S7-4c).
        self.note_edit();
        self.arm_autosave();
    }

    /// raw_lines 세대를 전진시킨다 — 캐시를 무효화한다 (S4-4).
    ///
    /// Why: `raw_lines` 를 변경하는 모든 경로가 이 함수를 호출해야 stale 캐시를 막을 수 있다.
    pub(crate) fn bump_version(&self) {
        self.raw_version.set(self.raw_version.get().wrapping_add(1));
    }

    /// 파싱·렌더 결과를 반환한다. 세대가 같으면 캐시를 재사용한다 (S4-4/D7).
    pub(crate) fn rendered_lines(&self, raw_lines: &[String]) -> Rc<Vec<ProcessedLine>> {
        let version = self.raw_version.get();
        let cached_version = self.render_cache.borrow().as_ref().map(|c| c.version);
        if should_reuse_cache(cached_version, version)
            && let Some(cache) = self.render_cache.borrow().as_ref()
        {
            return cache.rendered.clone();
        }

        let full_text = raw_lines.join("\n");
        let rendered = match parse_pgml(&full_text) {
            Ok(doc) => {
                self.clear_parse_error();
                Rc::new(UIRenderer.render_with_raw_lines(&doc, raw_lines))
            }
            Err(e) => {
                // Why: 무음 폴백 대신 사용자에게 한글 오류를 노출 (Sprint 1 T8)
                self.notify_parse_error(&e.to_string());
                // Why 원문 폴백인가: 빈 문서를 렌더하면 span 이 모두 사라져 **모든 라인의 표시가
                //      소실**된다. 편집 중 일시 문법 오류에도 화면·편집 경로는 유지한다.
                Rc::new(UIRenderer.render_raw_fallback(raw_lines))
            }
        };
        *self.render_cache.borrow_mut() = Some(RenderCache {
            version,
            rendered: rendered.clone(),
        });
        rendered
    }

    /// raw_lines 변경 후 document_text와 모델을 동기화한다.
    ///
    /// Why: 원문 텍스트는 즉시 반영하되, 무거운 재파싱·모델 갱신은 디바운스로 미룬다 (S4-3).
    pub(crate) fn sync_document(&self) {
        let raw_lines = self.raw_lines.borrow();
        let full = raw_lines.join("\n");
        drop(raw_lines);

        if let Some(ui) = self.ui.upgrade() {
            ui.set_document_text(full.into());
        }
        // Why: 원문이 바뀌었으므로 캐시 세대를 전진시킨 뒤 갱신을 예약한다 (S4-4).
        self.bump_version();
        // Why: 모든 편집 경로의 단일 수렴점이므로 스냅샷 스케줄의 편집 시각도 여기서 남긴다 (S7-4c).
        self.note_edit();
        // Why 여기서 미는가: 열기/신규/편집/치환이 모두 이 지점을 지나므로 Explorer 배선이 1곳이다.
        self.refresh_explorer_ui();
        self.request_refresh();
    }

    /// 재파싱을 예약한다(디바운스 단일 진입점). 연속 호출은 마지막 호출 기준으로 병합된다.
    pub(crate) fn request_refresh(&self) {
        self.refresh_debounce.request();
        let weak = self.self_weak.borrow().clone();
        self.refresh_timer.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(DEBOUNCE_MS),
            move || {
                if let Some(this) = weak.upgrade() {
                    this.run_deferred_refresh();
                }
            },
        );
    }

    /// 예약된 갱신을 1회 실행한다. 예약이 없으면 아무 것도 하지 않는다.
    fn run_deferred_refresh(&self) {
        if !self.refresh_debounce.take() {
            return; // Why: 병합 후 중복 발화 방지
        }
        self.refresh_model();
        // Why: 디바운스(150ms)를 통과했으므로 그때서야 idle 스냅샷 타이머를 예약한다 (S7-4c).
        self.arm_autosave();
    }

    /// "저장하시겠습니까?" 대화상자를 표시한다.
    pub(crate) fn confirm_save_if_dirty(&self) -> bool {
        if !*self.is_dirty.borrow() {
            return true;
        }
        let file_name = self
            .ui
            .upgrade()
            .map(|ui| ui.get_file_name().to_string())
            .unwrap_or_default();
        let result = rfd::MessageDialog::new()
            .set_title("PGML Editor")
            .set_description(self.tr_fmt("dialog.save_changes", &[("name", file_name.clone())]))
            .set_buttons(rfd::MessageButtons::YesNoCancel)
            .show();
        match result {
            rfd::MessageDialogResult::Yes => {
                let is_untitled = file_name == "Untitled.pgml";
                if is_untitled {
                    self.handle_save_as();
                } else {
                    self.handle_save();
                }
                !*self.is_dirty.borrow()
            }
            rfd::MessageDialogResult::No => true,
            _ => false,
        }
    }

    // ── 콜백 등록 ─────────────────────────────────────────────────

    /// 모든 Slint 콜백을 등록한다. `self`의 Rc 참조를 클로저가 공유한다.
    pub fn register_callbacks(self: &Rc<Self>, ui: &MainWindow) {
        let this = self.clone();

        // Why 캔버스 폭 통지인가: 사전 계산 래핑 예산이 창 폭을 따라야 좁은 열에서 넘치지 않는다.
        ui.on_canvas_width_changed({
            let this = this.clone();
            move |w| this.handle_canvas_width_changed(w)
        });

        ui.on_line_edited({
            let this = this.clone();
            move |idx, new_text| this.handle_line_edited(idx, &new_text)
        });

        ui.on_line_navigation_requested({
            let this = this.clone();
            move |cl, dir| this.handle_line_navigation(cl, dir)
        });

        ui.on_insert_tab({
            let this = this.clone();
            move |idx, pos| this.handle_insert_tab(idx, pos)
        });

        // Why: Shift+Tab(outdent) 배선 — 깊이 감소 편집 경로 (ADR-S6F §3.3-4, F9).
        ui.on_outdent({
            let this = this.clone();
            move |idx, pos| this.handle_outdent(idx, pos)
        });

        // 툴바 스타일 버튼
        // Why 속성별 닫기 태그인가: `[/TC]` 는 **모든** 서식을 한꺼번에 해제해 부분 해제·중첩이
        //      불가능했다(MV-ED-04 · retired). `[/B]`/`[/I]`/`[/UL]` 는 렉서의 개별 닫기 경로와 1:1 이다.
        ui.on_bold_requested({
            let this = this.clone();
            move || this.apply_tag("[B]", "[/B]")
        });
        ui.on_italic_requested({
            let this = this.clone();
            move || this.apply_tag("[I]", "[/I]")
        });
        ui.on_underline_requested({
            let this = this.clone();
            move || this.apply_tag("[U]", "[/UL]")
        });
        // Why (WS7-22 / UX3): 취소선·강조·색상은 명세가 지원하는데 진입점이 없었다(X5).
        //      닫기는 속성별 태그(`[/CL]`/`[/HL]`/`[/C]`)를 써서 부분 해제를 보존한다.
        ui.on_strike_requested({
            let this = this.clone();
            move || this.apply_tag("[CL]", "[/CL]")
        });
        ui.on_highlight_requested({
            let this = this.clone();
            move || this.apply_tag("[HL]", "[/HL]")
        });
        // 색상은 값 선택 UI 가 없다 — 기본 `[C=red]` 한 색만 노출하고 값 변경은 원문 편집에 맡긴다.
        ui.on_color_requested({
            let this = this.clone();
            move || this.apply_tag("[C=red]", "[/C]")
        });
        // Why (WS7-22): 제목·목록·인용·코드는 **블록** 태그다 — ADR-004 G1(라인 시작 전용) 때문에
        //      인라인 토글로는 표현할 수 없다. 순수 변환(`block_ops`)으로 분리해 배선한다.
        ui.on_heading_requested({
            let this = this.clone();
            move || this.handle_toggle_heading()
        });
        ui.on_list_requested({
            let this = this.clone();
            move || this.handle_toggle_list()
        });
        ui.on_quote_requested({
            let this = this.clone();
            move || this.handle_toggle_quote()
        });
        ui.on_code_block_requested({
            let this = this.clone();
            move || this.handle_toggle_code_block()
        });
        // (제거) 링크 삽입 콜백 — PGML 명세에 링크 문법이 없어 미지원으로 확정 (Sprint 1 T7)

        // 테이블 편집
        ui.on_table_cell_edited({
            let this = this.clone();
            move |li, ri, ci, txt| this.handle_table_cell_edited(li, ri, ci, &txt)
        });
        ui.on_table_cell_edit_confirmed({
            let this = this.clone();
            move |li, ri, ci| this.handle_table_cell_confirm_edit(li, ri, ci)
        });
        ui.on_table_cell_tab_inserted({
            let this = this.clone();
            move |li, ri, ci, pos| this.handle_table_cell_tab_inserted(li, ri, ci, pos)
        });
        ui.on_table_title_edited({
            let this = this.clone();
            move |li, t| this.handle_table_title_edited(li, &t)
        });
        ui.on_table_row_added({
            let this = this.clone();
            move |li, ri, nc| this.handle_table_row_added(li, ri, nc)
        });
        // 행 삭제 (MV-ED-15) — 표 전체 삭제(`on_table_delete_requested`)와 다른 경로다.
        ui.on_table_row_deleted({
            let this = this.clone();
            move |li, ri| this.handle_table_row_deleted(li, ri)
        });
        ui.on_table_col_added({
            let this = this.clone();
            move |li, ci| this.handle_table_col_added(li, ci)
        });
        ui.on_table_delete_requested({
            let this = this.clone();
            move |li| this.handle_table_delete(li)
        });
        ui.on_array_requested({
            let this = this.clone();
            move || this.handle_insert_table()
        });

        // 파일 제어
        ui.on_new_clicked({
            let this = this.clone();
            move || this.handle_new_document()
        });
        ui.on_open_requested({
            let this = this.clone();
            move || this.handle_open_file()
        });
        // 최근 문서 클릭 — 인덱스→경로 해석은 저장소 정본이 한다 (S8-1).
        ui.on_recent_activated({
            let this = this.clone();
            move |idx| this.handle_recent_activated(idx)
        });
        ui.on_save_requested({
            let this = this.clone();
            move || this.handle_save()
        });
        ui.on_save_as_requested({
            let this = this.clone();
            move || this.handle_save_as()
        });
        ui.on_export_pdf_requested({
            let this = this.clone();
            move || this.handle_export_pdf()
        });
        // Why: HTML/Markdown 내보내기 노출 — PDF 패턴 복제 (S5-7 / ADR-S5 F2).
        ui.on_export_html_requested({
            let this = this.clone();
            move || this.handle_export_html()
        });
        ui.on_export_markdown_requested({
            let this = this.clone();
            move || this.handle_export_markdown()
        });
        // Why: 문서 보수적 정규화 명령 배선 (S7-3b / ADR-S7 §2.4).
        ui.on_format_requested({
            let this = this.clone();
            move || this.handle_format_document()
        });

        // 라인 편집 (Split/Merge)
        ui.on_split_line({
            let this = this.clone();
            move |idx, off| this.handle_split_line(idx, off)
        });
        ui.on_merge_line({
            let this = this.clone();
            move |idx| this.handle_merge_line(idx)
        });

        // 편집 이력 (S4-5)
        ui.on_undo_requested({
            let this = this.clone();
            move || this.undo()
        });
        ui.on_redo_requested({
            let this = this.clone();
            move || this.redo()
        });

        // 찾기/치환 (S4-6/D9=A: 매치 선택 이동만, 렌더 타입 변경 없음)
        ui.on_search_next_requested({
            let this = this.clone();
            move |query| {
                let Some(ui) = this.ui.upgrade() else {
                    return;
                };
                let line = (ui.get_current_line() - 1).max(0) as usize;
                let off = ui.get_active_cursor_position().max(0) as usize;
                match this.find_next(&query, Some((line, off))) {
                    Some((l, s, e)) => {
                        ui.set_current_line(l as i32 + 1);
                        ui.set_restore_selection_start(s as i32);
                        ui.set_restore_selection_end(e as i32);
                        ui.set_restore_cursor_idx(l as i32);
                    }
                    None => this.toast("검색 결과가 없습니다"),
                }
            }
        });
        ui.on_search_replace_requested({
            let this = this.clone();
            move |query, replacement| {
                if this.replace_current(&query, &replacement) {
                    this.toast("1건 치환됨");
                } else {
                    this.toast("치환할 매치가 없습니다");
                }
            }
        });
        ui.on_search_replace_all_requested({
            let this = this.clone();
            move |query, replacement| {
                let n = this.replace_all(&query, &replacement);
                if n == 0 {
                    this.toast("치환할 매치가 없습니다");
                } else {
                    this.toast(format!("{}건 치환됨", n));
                }
            }
        });

        // 설정
        ui.on_table_edit_mode_changed({
            let this = this.clone();
            move |mode| {
                let mut prefs = crate::config::load_preferences();
                // Why 매핑 단일화: 시작 시퀀스와 같은 변환을 쓴다(S7-5a) — 복제 시 값이 갈린다.
                prefs.table_edit_mode = crate::config::TableEditMode::from_index(mode);
                crate::config::save_preferences(&prefs);
                let _ = this;
            }
        });

        // 설정 화면 진입 — 디스크 값을 다시 읽어 화면 표시를 정본과 일치시킨다 (S7-5a).
        ui.on_settings_opened({
            let this = this.clone();
            move || this.handle_settings_opened()
        });
    }

    /// 설정 화면 진입 시 사용자 설정을 재로드해 UI 에 반영한다 (S7-5a).
    ///
    /// Why 재로드하는가: 설정 파일은 편집기 밖(수동 편집·다른 인스턴스)에서 바뀔 수 있으므로
    /// **화면 진입 시점의 디스크 값**이 정본이다. 시작 시퀀스가 읽은 사본을 계속 쓰면
    /// 사용자가 화면에서 보는 값과 저장된 값이 어긋난다.
    pub fn handle_settings_opened(&self) {
        let prefs = crate::config::load_preferences();
        // Why 로케일도 다시 읽는가: 설정 파일의 `language` 를 밖에서 바꾼 사용자가
        // 설정 화면을 여는 순간이 라벨을 갱신할 유일한 계기다 (S8-4).
        let (strings, _outcome) = i18n::load_strings(&prefs.language);
        self.set_locale(prefs.language);
        if let Some(ui) = self.ui.upgrade() {
            ui.set_table_edit_mode(prefs.table_edit_mode.to_index());
            ui.set_strings(strings);
        }
        // Why: Explorer 경로 안내 문구는 로케일을 타므로 라벨 교체 후 다시 배포한다.
        self.refresh_explorer_ui();
    }

    /// 창 닫기 요청을 처리한다. dirty 상태면 저장 확인 대화상자를 표시한다.
    pub fn handle_close_requested(&self) -> bool {
        self.confirm_save_if_dirty()
    }
}

#[cfg(test)]
mod explorer_panel_tests {
    use super::document_path_label;
    use crate::i18n::Locale;
    use std::path::PathBuf;

    #[test]
    fn path_label_prefers_full_path() {
        let path = PathBuf::from("/docs/report.pgml");
        assert_eq!(
            document_path_label(Some(&path), Locale::Ko),
            "/docs/report.pgml",
            "저장된 문서는 전체 경로를 보여준다"
        );
    }

    #[test]
    fn path_label_falls_back_for_unsaved_document() {
        assert_eq!(
            document_path_label(None, Locale::Ko),
            "저장되지 않음",
            "신규 문서는 빈 문자열이 아니라 안내 문구여야 한다"
        );
        assert_eq!(
            document_path_label(None, Locale::En),
            "Not saved yet",
            "안내 문구는 로케일을 따라야 한다(S8-4)"
        );
    }
}

#[cfg(test)]
mod debounce_tests {
    use super::{DEBOUNCE_MS, DebounceState};

    /// SDD S4-3 Exit Condition: 연속 N회 요청은 1회 실행으로 수렴해야 한다.
    #[test]
    fn consecutive_requests_coalesce_into_single_run() {
        let d = DebounceState::default();
        for _ in 0..10 {
            d.request();
        }
        assert!(d.take(), "첫 take 는 갱신을 실행해야 한다");
        assert!(!d.take(), "연속 요청 10회는 1회 실행으로 수렴해야 한다");
    }

    #[test]
    fn take_without_request_is_noop() {
        let d = DebounceState::default();
        assert!(!d.take(), "예약 없는 take 는 실행하지 않는다");
    }

    #[test]
    fn request_after_take_schedules_again() {
        let d = DebounceState::default();
        d.request();
        assert!(d.take());
        d.request();
        assert!(d.take(), "새 요청은 다시 실행 예약되어야 한다");
    }

    /// 결정 기록 D6=A: 임계값은 150ms 로 고정한다.
    #[test]
    fn debounce_threshold_is_150ms() {
        assert_eq!(DEBOUNCE_MS, 150);
    }
}

#[cfg(test)]
mod render_cache_tests {
    use super::should_reuse_cache;

    /// SDD S4-4 Exit Condition: 세대가 같을 때만 캐시를 재사용한다.
    #[test]
    fn reuses_only_on_matching_version() {
        assert!(should_reuse_cache(Some(3), 3), "동일 세대는 캐시 히트");
        assert!(!should_reuse_cache(Some(2), 3), "세대 불일치는 캐시 미스");
        assert!(!should_reuse_cache(None, 0), "캐시 없음은 미스");
    }

    /// 편집(버전 증가) 후에는 반드시 미스여야 한다 — stale 렌더 방지.
    #[test]
    fn version_bump_invalidates_cache() {
        let cached = 7u64;
        assert!(should_reuse_cache(Some(cached), cached));
        let after_edit = cached.wrapping_add(1);
        assert!(!should_reuse_cache(Some(cached), after_edit));
    }
}
