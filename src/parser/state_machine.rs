use crate::parser::ast::{InlineStyle, StyleStack};
use crate::parser::lexer::{ColorVal, SpanAttr, Token};

/// 파서 블록 상태 머신
/// PGML v3: NONE / TABLE / TABLEROW / FOOTNOTE 상태를 추적합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockState {
    None,     // 일반 문장
    Table,    // [TBL] 내부
    TableRow, // [TB] 내부 (실제 데이터 수집)
    Footnote, // [fn] 내부
}

pub struct StateMachine {
    pub state_stack: Vec<BlockState>,
    pub style_stack: StyleStack,
}

impl StateMachine {
    pub fn new() -> Self {
        StateMachine {
            state_stack: vec![BlockState::None],
            style_stack: StyleStack::default(),
        }
    }

    pub fn current(&self) -> BlockState {
        *self.state_stack.last().unwrap_or(&BlockState::None)
    }

    /// 토큰을 수신하여 블록 상태 및 인라인 스타일 스택을 처리합니다.
    pub fn process_token(&mut self, token: &Token) {
        // Table 내부에서는 [/TBL] 이외의 모든 토큰 무시 (Lenient / 패스스루)
        if self.current() == BlockState::Table {
            match token {
                Token::TableClose => {
                    self.pop_if(BlockState::Table);
                }
                Token::TableBodyOpen => {
                    self.state_stack.push(BlockState::TableRow);
                }
                _ => {}
            }
            return;
        }

        // TableRow 내부에서는 [/TB] 이외의 모든 토큰 무시
        if self.current() == BlockState::TableRow {
            if *token == Token::TableBodyClose {
                self.pop_if(BlockState::TableRow);
            }
            return;
        }

        // Footnote 내부에서는 [/fn] 이외의 인라인 파싱 등을 지원하지만,
        // 닫는 태그를 먼저 확인합니다.
        if self.current() == BlockState::Footnote {
            if *token == Token::FootnoteClose {
                self.pop_if(BlockState::Footnote);
            }
            // 그 외 토큰은 일반 모드처럼 처리 가능 (각주 내부 서식)
        }

        match token {
            // ── 블록 태그 처리 ───────────────────────────────────────────────
            Token::TableOpen => {
                self.state_stack.push(BlockState::Table);
            }
            Token::FootnoteOpen(_) => {
                self.state_stack.push(BlockState::Footnote);
            }

            // ── 인라인 스타일 span 열기 ───────────────────────────────────────
            Token::SpanOpen(attrs) => {
                for attr in attrs {
                    let style = match attr {
                        SpanAttr::Bold => InlineStyle::Bold,
                        SpanAttr::Italic => InlineStyle::Italic,
                        SpanAttr::Underline => InlineStyle::Underline,
                        SpanAttr::Strikethrough => InlineStyle::Strikethrough,
                        SpanAttr::Highlight => InlineStyle::Highlight,
                        SpanAttr::Color(color_val) => {
                            let color_str = match color_val {
                                ColorVal::Named(s) => s.clone(),
                                ColorVal::Hex(s) => s.clone(),
                                ColorVal::Rgb(r, g, b) => format!("RGB({},{},{})", r, g, b),
                                ColorVal::Cmyk(c, m, y, k) => format!("CMYK({},{},{},{})", c, m, y, k),
                            };
                            InlineStyle::Color(color_str)
                        }
                    };
                    self.style_stack.push(style);
                }
            }

            // ── 인라인 스타일 span 닫기 ───────────────────────────────────────
            Token::SpanClose(None) => {
                // [/TC] 또는 [/] -> 모든 스타일 전체 초기화
                self.style_stack.reset();
            }
            Token::SpanClose(Some(tag_name)) => {
                // [/B], [/적] 등 개별 스타일 해제
                let target_style = match tag_name.as_str() {
                    "B" => InlineStyle::Bold,
                    "I" => InlineStyle::Italic,
                    "UL" => InlineStyle::Underline,
                    "CL" => InlineStyle::Strikethrough,
                    "HL" => InlineStyle::Highlight,
                    _ => InlineStyle::Color(tag_name.clone()),
                };
                self.style_stack.close(&target_style);
            }

            _ => {}
        }
    }

    fn pop_if(&mut self, expected: BlockState) {
        if self.current() == expected {
            self.state_stack.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::lexer::Lexer;

    #[test]
    fn test_table_block_states() {
        let input = "[TBL][TB]row1\nrow2[/TB][/TBL]";
        let mut sm = StateMachine::new();
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize();

        // 1. [TBL]
        sm.process_token(&tokens[0]);
        assert_eq!(sm.current(), BlockState::Table);

        // 2. [TB]
        sm.process_token(&tokens[1]);
        assert_eq!(sm.current(), BlockState::TableRow);

        // 3. [/TB]
        sm.process_token(&tokens[5]);
        assert_eq!(sm.current(), BlockState::Table);

        // 4. [/TBL]
        sm.process_token(&tokens[6]);
        assert_eq!(sm.current(), BlockState::None);
    }

    #[test]
    fn test_inline_spans_in_state_machine() {
        let input = "[B I] Text [/TC]";
        let mut sm = StateMachine::new();
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize();

        sm.process_token(&tokens[0]);
        assert_eq!(sm.style_stack.nodes.len(), 2);

        sm.process_token(&tokens[2]); // [/TC]
        assert!(sm.style_stack.is_empty());
    }

    #[test]
    fn test_style_reset_with_slash() {
        let input = "[B I] Text [/]";
        let mut sm = StateMachine::new();
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize();

        sm.process_token(&tokens[0]);
        assert_eq!(sm.style_stack.nodes.len(), 2);

        sm.process_token(&tokens[2]); // [/]
        assert!(sm.style_stack.is_empty());
    }
}
