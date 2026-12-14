//! 코드 블록(`[CD]` … `[/CD]`) 토큰화.
//!
//! Why(분리 이유): 코드 블록 내부는 인라인 문법이 적용되지 않는 리터럴 영역이다(§1.3 G9, L2-1).
//!      표/인라인과 규칙이 섞이면 백틱·태그가 사용자 코드에서 소거되므로 별도 모듈로 격리한다.

use super::{Lexer, Token};

impl<'a> Lexer<'a> {
    /// `in_code_block` 상태에서 한 토큰을 만든다.
    ///
    /// Why: 코드 블록 내부는 리터럴이다 — 백틱도 이스케이프로 소비하지 않는다 (§1.3 G9, L2-1).
    ///      텍스트는 개행 또는 `[/CD]` 까지 그대로 수집한다.
    pub(super) fn next_code_block_token(&mut self) -> Option<Token<'a>> {
        let remaining = &self.input[self.position..];

        if remaining.starts_with("[/CD]") || remaining.to_uppercase().starts_with("[/CD]") {
            self.in_code_block = false;
            self.position += 5;
            return Some(Token::CodeBlockClose);
        }

        let mut text_buf = String::new();
        let mut idx = 0;
        let chars: Vec<char> = remaining.chars().collect();
        while idx < chars.len() {
            let c = chars[idx];
            if c == '\n' {
                break;
            }
            let rem_sub: String = chars[idx..].iter().collect();
            if rem_sub.to_uppercase().starts_with("[/CD]") {
                break;
            }

            text_buf.push(c);
            idx += 1;
        }

        if !text_buf.is_empty() {
            let consumed_bytes: usize = remaining.chars().take(idx).map(|c| c.len_utf8()).sum();
            self.position += consumed_bytes;
            return Some(Token::Text(text_buf));
        }

        None
    }

    /// `[CD]`/`[CD lang]` 여는 태그 판정 — 라인 시작(선행 공백 허용)에서만 유효하다 (§1.3 G1).
    ///
    /// - `None` — 코드 블록 태그가 아님(다른 분기가 판정한다).
    /// - `Some(Text)` — 문장 중간의 `[CD]` 는 리터럴 텍스트다(L2-2).
    pub(super) fn parse_code_block_open(
        &mut self,
        inner: &str,
        trimmed: &str,
        upper: &str,
        consumed: usize,
        is_line_start: bool,
    ) -> Option<Token<'a>> {
        if !(upper.starts_with("CD ") || upper == "CD") {
            return None;
        }

        if !is_line_start {
            // Why: 문장 중간 [CD] 는 리터럴 텍스트다 — 종전에는 코드 블록이 열려
            //      문서 전체가 UnclosedTag 로 실패했다 (L2-2).
            self.position += consumed;
            return Some(Token::Text(format!("[{}]", inner)));
        }

        let lang = if upper.starts_with("CD ") {
            Some(trimmed[3..].trim().to_string())
        } else {
            None
        };
        self.in_code_block = true;
        self.position += consumed;
        Some(Token::CodeBlockOpen(lang))
    }
}
