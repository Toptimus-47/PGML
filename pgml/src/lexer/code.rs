//! 코드 블록(`[CD]` … `[/CD]`) 토큰화.
//!
//! Why(분리 이유): 코드 블록 내부는 인라인 문법이 적용되지 않는 리터럴 영역이다(§1.3 G9, L2-1).
//!      표/인라인과 규칙이 섞이면 백틱·태그가 사용자 코드에서 소거되므로 별도 모듈로 격리한다.

use super::{Lexer, Token};

/// `[/CD]` 접두 판정 — ASCII 5바이트 대소문자 무시 비교.
///
/// Why 바이트 비교인가: 종전에는 문서 **잔여 전체**를 `to_uppercase()` 로 복사한 뒤 비교해
///      코드 블록 라인마다 O(잔여) 비용이 들었다(O(n^2), PERF-1). `[/CD]` 는 ASCII 5바이트
///      고정 패턴이므로 선두만 대소문자 무시 비교하면 판정 의미가 동일하다.
fn code_close_at(bytes: &[u8], at: usize) -> bool {
    const CLOSE: &[u8; 5] = b"[/CD]";
    match bytes.get(at..at + CLOSE.len()) {
        Some(window) => window.eq_ignore_ascii_case(CLOSE),
        None => false,
    }
}

impl<'a> Lexer<'a> {
    /// `in_code_block` 상태에서 한 토큰을 만든다.
    ///
    /// Why: 코드 블록 내부는 리터럴이다 — 백틱도 이스케이프로 소비하지 않는다 (§1.3 G9, L2-1).
    ///      텍스트는 개행 또는 `[/CD]` 까지 그대로 수집한다.
    pub(super) fn next_code_block_token(&mut self) -> Option<Token<'a>> {
        let remaining = &self.input[self.position..];
        let bytes = remaining.as_bytes();

        if code_close_at(bytes, 0) {
            self.in_code_block = false;
            self.position += 5;
            return Some(Token::CodeBlockClose);
        }

        // Why 라인 슬라이스 한정인가: 스캔은 어차피 개행에서 멈춘다 — 잔여 전체를 Vec<char> 로
        //      복사하는 대신 현재 라인만 보면 의미가 동일하면서 O(라인) 이 된다 (PERF-1).
        let line_end = remaining.find('\n').unwrap_or(remaining.len());
        let line = &remaining[..line_end];
        let line_bytes = line.as_bytes();

        // 닫는 태그 직전까지가 텍스트다 — 문자 경계를 유지하며 바이트 오프셋을 누적한다.
        let mut cut = line.len();
        for (i, _) in line.char_indices() {
            if code_close_at(line_bytes, i) {
                cut = i;
                break;
            }
        }

        if cut == 0 {
            return None;
        }
        self.position += cut;
        Some(Token::Text(line[..cut].to_string()))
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
