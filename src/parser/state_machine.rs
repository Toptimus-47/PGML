use crate::parser::lexer::Token;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockState {
    None,       // 일반 문장
    Table,      // 표 데이터 수집 모드
    Footnote,   // 각주
    Code,       // 소스코드 블록 우회 모드
}

pub struct StateMachine {
    pub current_state: BlockState,
}

impl StateMachine {
    pub fn new() -> Self {
        StateMachine {
            current_state: BlockState::None,
        }
    }

    pub fn process_token(&mut self, token: &Token) {
        match (self.current_state, token) {
            (BlockState::None, Token::TableOpen) => {
                self.current_state = BlockState::Table;
            }
            (BlockState::None, Token::CodeOpen(_)) => {
                self.current_state = BlockState::Code;
            }
            (BlockState::Table, Token::TableClose) => {
                self.current_state = BlockState::None;
            }
            // Fault tolerance: if no tabs in a line inside Table, fallback
            (BlockState::Table, Token::Newline) => {
                // In a real implementation we would check for \t in the row
            }
            (BlockState::Code, Token::CodeClose) => {
                self.current_state = BlockState::None;
            }
            _ => {}
        }
    }
}
