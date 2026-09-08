// Slint로 생성된 UI 타입(MainWindow 등)은 lib 크레이트의 include_modules!()가 제공한다.
// 이진(binary)은 lib의 공개 API만 사용하는 얇은 진입점으로 유지한다.
use pgml_editor::handlers::EditorHandlers;
use pgml_editor::MainWindow;
use slint::ComponentHandle;

#[tokio::main]
async fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;

    // Load preferences
    let prefs = pgml_editor::config::load_preferences();
    let initial_table_mode = match prefs.table_edit_mode {
        pgml_editor::config::TableEditMode::Wysiwyg => 0,
        pgml_editor::config::TableEditMode::Hybrid => 1,
        pgml_editor::config::TableEditMode::Text => 2,
    };
    ui.set_table_edit_mode(initial_table_mode);

    // Load initial document
    let initial_text =
        std::fs::read_to_string("Documents/PGML_Specification.PGML").unwrap_or_default();
    ui.set_document_text(initial_text.clone().into());
    let mut raw_lines: Vec<String> = initial_text.lines().map(|s| s.to_string()).collect();
    if raw_lines.is_empty() {
        raw_lines.push(String::new());
    }

    // EditorHandlers::new() internally creates lines_model and sets document_lines on UI
    let handlers = EditorHandlers::new(&ui, raw_lines);
    handlers.register_callbacks(&ui);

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
