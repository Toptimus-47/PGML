// Slint로 생성된 UI 타입(MainWindow 등)은 lib 크레이트의 include_modules!()가 제공한다.
// 이진(binary)은 lib의 공개 API만 사용하는 얇은 진입점으로 유지한다.
use pgml_editor::MainWindow;
use pgml_editor::autosave::Snapshot;
use pgml_editor::cli;
use pgml_editor::handlers::EditorHandlers;
use pgml_editor::i18n::{self, Locale};
use pgml_editor::recent::RecentStore;
use pgml_editor::startup::{self, RecoveryChoice, RecoveryPrompt};
use slint::ComponentHandle;

/// rfd 기반 복구 프롬프트 — 시작 시퀀스가 GUI 를 알지 않도록 주입하는 유일한 지점 (S7-4b).
///
/// Why 대화상자가 이진에 있는가: `startup` 모듈은 판정·삭제만 책임지고, 창을 띄우는 코드는
/// GUI 크레이트의 최상층에만 둔다. 덕분에 복구 분기는 rfd 없이 단위 테스트된다.
struct RfdRecoveryPrompt;

impl RecoveryPrompt for RfdRecoveryPrompt {
    fn ask(&self, snapshot: &Snapshot, locale: Locale) -> RecoveryChoice {
        let origin = startup::origin_label(snapshot, locale);
        // i18n:S8 — 복구 프롬프트 제목·본문·버튼은 카탈로그가 소유한다 (S8-4)
        let result = rfd::MessageDialog::new()
            .set_title(i18n::tr(&locale, "dialog.recovery_title"))
            .set_description(i18n::tr_fmt(
                &locale,
                "dialog.recovery_body",
                &[("origin", origin)],
            ))
            .set_buttons(rfd::MessageButtons::YesNoCancelCustom(
                i18n::tr(&locale, "dialog.recovery_recover"),
                i18n::tr(&locale, "dialog.recovery_discard"),
                i18n::tr(&locale, "dialog.recovery_defer"),
            ))
            .show();

        match result {
            rfd::MessageDialogResult::Yes => RecoveryChoice::Recover,
            rfd::MessageDialogResult::No => RecoveryChoice::Discard,
            // Why: 닫기(X)·취소는 데이터를 지우지 않는다 — 스냅샷을 보존하고 시작 문서로 진행.
            _ => RecoveryChoice::Defer,
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), slint::PlatformError> {
    // Why CLI 해석이 GUI 생성보다 먼저인가: `--version`/`--help` 는 창을 띄우지 않고 끝나야 한다.
    let initial_file = match cli::parse(std::env::args().skip(1)) {
        Ok(cli::CliCommand::Run { initial_file }) => initial_file,
        Ok(cli::CliCommand::Version) => {
            println!("{}", cli::version_line());
            return Ok(());
        }
        Ok(cli::CliCommand::Help) => {
            println!("{}", cli::help_text());
            return Ok(());
        }
        Err(error) => {
            // Why 2 인가: 사용법 오류가 정상 종료(0)와 구분되어야 스크립트·패키지가 감지한다.
            eprintln!("{error}\n\n{}", cli::help_text());
            std::process::exit(2);
        }
    };

    // ① 경로 → ② prefs → ③ 스냅샷 검사 → ④ 복구/폐기 프롬프트 → ⑤ 문서 결정.
    // Why 복구가 먼저인가: 강제 종료된 작업을 시작 문서로 덮으면 복구가 무의미해진다 (ADR-S7 §2.5).
    let outcome = startup::prepare_startup_with(&RfdRecoveryPrompt, initial_file.as_deref());

    let ui = MainWindow::new()?;
    // About 오버레이 버전 표기 — 패키지 버전 파생(배포 파이프라인 P0-5).
    ui.set_about_version(cli::version_label().into());
    // 로케일 라벨 주입 — 표면 전체가 `strings` 하나만 받는다 (S8-3, `D-S8-2=A`).
    ui.set_strings(outcome.strings.clone());
    // Why: 매핑은 `TableEditMode::to_index` 단일 구현 — 설정 화면 재로드(S7-5a)와 같은 규칙.
    ui.set_table_edit_mode(outcome.prefs.table_edit_mode.to_index());

    let view = outcome.document.view();
    ui.set_document_text(view.text.clone().into());

    // ⑥ 핸들러 등록 — 시작 시퀀스가 해석한 저장소를 그대로 넘겨 경로가 갈라지지 않게 한다.
    // Why 최근 저장소도 시작 경로로 만드는가: 실행 디렉터리와 무관한 캐시 경로여야 한다 (ADR-S8 R3).
    let handlers = EditorHandlers::with_stores(
        &ui,
        view.lines.clone(),
        outcome.store.clone(),
        RecentStore::from_paths(&outcome.paths),
    );
    // Why 여기서 주입하는가: Rust 토스트·대화상자 문구의 로케일 정본은 설정 파일이다 (S8-4).
    handlers.set_locale(outcome.prefs.language);
    startup::apply_document_state(&ui, &handlers, &view);
    handlers.register_callbacks(&ui);

    // Why 1건만: 토스트는 단일 슬롯이다 — 우선순위가 가장 높은 알림만 보여준다.
    if let Some(notice) = outcome.notices.first() {
        ui.set_toast_message(notice.clone().into());
        ui.set_show_toast(true);
    }

    // 창 닫기 요청 처리 — dirty 상태면 저장 확인 대화상자 표시
    let handlers_clone = handlers.clone();
    ui.window().on_close_requested(move || {
        if handlers_clone.handle_close_requested() {
            slint::CloseRequestResponse::HideWindow
        } else {
            slint::CloseRequestResponse::KeepWindowShown
        }
    });

    ui.run()
}
