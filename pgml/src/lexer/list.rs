//! 목록·인용 표식과 들여쓰기 깊이 계산 (ADR-S6 §2.1).
//!
//! Why(분리 이유): 중첩 판정은 "깊이만 계산하고 판정은 파서가 한다"는 계약 위에 서 있다.
//!      깊이 계산과 표식 인식이 다른 규칙과 뒤섞이면 들여쓴 표식이 텍스트로 새어 중첩이 깨진다.

use super::{INDENT_SPACES_PER_LEVEL, Lexer, MAX_NEST_DEPTH, Token};

impl<'a> Lexer<'a> {
    /// 현재 위치가 속한 라인의 선행 화이트스페이스 깊이를 계산한다.
    ///
    /// Why: 공백 3+ 스킵 규칙이 이미 공백을 일부 소비한 뒤일 수 있으므로 "남은 문자열"이 아니라
    ///      라인 전체 접두부를 기준으로 계산해야 탭/공백 혼용에서도 깊이가 일관된다.
    ///      탭이 1개라도 있으면 탭 개수만 사용한다(탭 우선, §1.5.1).
    pub(super) fn leading_indent(&self) -> u8 {
        let upto = self.position.min(self.input.len());
        let line_start = self.input[..upto].rfind('\n').map(|nl| nl + 1).unwrap_or(0);

        let mut tabs = 0usize;
        let mut spaces = 0usize;
        for ch in self.input[line_start..].chars() {
            match ch {
                '\t' => tabs += 1,
                ' ' => spaces += 1,
                _ => break,
            }
        }
        let level = if tabs > 0 {
            tabs
        } else {
            spaces / INDENT_SPACES_PER_LEVEL
        };
        level.min(MAX_NEST_DEPTH as usize) as u8
    }

    /// 라인 시작의 목록·인용 표식을 소비하고 토큰을 돌려준다.
    ///
    /// Why: 표식은 "라인 시작(선행 공백·탭 허용)"에서 유효하다 (§1.5.2, ADR-S6 §2.1-2).
    ///      종전에는 엄격한 라인 시작만 인정해 들여쓴 표식이 텍스트로 새어 중첩이 불가능했다.
    ///      호출자(`next_token`)가 논리적 라인 시작을 보장한다.
    pub(super) fn next_list_marker(&mut self) -> Option<Token<'a>> {
        let remaining = &self.input[self.position..];
        let skip = remaining.len() - remaining.trim_start_matches([' ', '\t']).len();
        let marker_src = &remaining[skip..];
        let indent = self.leading_indent();

        // 1. 인용문
        if marker_src.starts_with("> ") {
            self.position += skip + 2;
            return Some(Token::BlockQuote { indent });
        }

        // 2. 순서 없는 리스트
        if marker_src.starts_with("- ") || marker_src.starts_with("* ") {
            self.position += skip + 2;
            return Some(Token::UnorderedList { indent });
        }

        // 3. 순서 있는 리스트 (#. 또는 # )
        if marker_src.starts_with("#. ") {
            self.position += skip + 3;
            return Some(Token::OrderedList { indent });
        }
        if marker_src.starts_with("# ") {
            self.position += skip + 2;
            return Some(Token::OrderedList { indent });
        }

        None
    }
}
