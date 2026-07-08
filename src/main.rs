slint::include_modules!();

mod parser;
use parser::lexer::Lexer;
use parser::state_machine::StateMachine;

#[tokio::main]
async fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;

    // Simple integration for prototyping
    let ui_handle = ui.as_weak();
    
    ui.on_document_text_changed(move |text| {
        let mut sm = StateMachine::new();
        let mut lexer = Lexer::new(&text);
        
        while let Some(token) = lexer.next_token() {
            sm.process_token(&token);
        }
    });

    ui.run()
}
