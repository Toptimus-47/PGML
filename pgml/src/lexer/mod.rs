//! PGML 렉서 — 토큰 정의, 렉서 상태, 토큰화 루프.
//!
//! Why(모듈 분리 이유): 1099줄 단일 파일에 표/코드/목록/인라인 문법이 뒤섞여 태그·구분자 규칙이
//!      영역마다 갈라졌다(N2 — 표 문법 삼중 구현). 공개 표면(`Token`/`SpanAttr`/`ColorVal`/`Lexer`)은
//!      이 모듈에 그대로 남기고, 영역별 인식만 하위 모듈로 위임한다(Task 5-3).
//!      외부 import 경로 `crate::parser::lexer::{Token, SpanAttr, ColorVal, Lexer}` 는 불변이다.
//!
//! - [`table`] 표 태그(주 경로 + WYSIWYG 복원 경로)
//! - [`code`] 코드 블록(리터럴 본문)
//! - [`list`] 목록·인용 표식과 들여쓰기 깊이
//! - [`inline`] 인라인 span·색상·텍스트 수집·백틱 이스케이프

use crate::error::ParseError;

mod code;
mod inline;
mod list;
mod table;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ColorVal {
    Named(String),
    Hex(String),
    Rgb(u8, u8, u8),
    Cmyk(u8, u8, u8, u8),
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SpanAttr {
    Bold,
    Italic,
    Underline,
    Strikethrough, // CL (가운뎃줄)
    Highlight,     // HL (강조)
    Color(ColorVal),
    // --- AST v2 확장 (SDD_Revision_AST_v2.md §2.1) ---
    /// 각주 참조 마커. AST(`parser::ast::InlineSpan`)에서 사용하며,
    /// 이 렉서/토크나이저 단계에서는 생성되지 않는다(각주는 Token::FootnoteOpen/Close로 별도 처리됨).
    FootnoteRef(u32),
    /// (확장 예약) PGML 명세에 아직 링크 문법이 없어 현재 파서는 생성하지 않음.
    Link(String),
    /// (확장 예약) PGML 명세에 아직 이미지 문법이 없어 현재 파서는 생성하지 않음.
    Image {
        src: String,
        alt: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Token<'a> {
    HeaderOpen(u8),
    TableOpen(Option<String>),
    TableClose,
    FootnoteOpen(Option<&'a str>),
    FootnoteClose,
    HorizontalRule,
    /// 순서 없는 목록 표식. `indent` = 선행 들여쓰기 깊이(0-based, `MAX_NEST_DEPTH` 클램프).
    /// Why: 자식/조상 판정은 parser 가 깊이 비교만으로 수행하게 하고 lexer 는 판정하지 않는다 (ADR-S6 §2.1).
    UnorderedList {
        indent: u8,
    },
    /// 순서 있는 목록 표식. `indent` 규칙은 `UnorderedList` 와 동일하다.
    OrderedList {
        indent: u8,
    },
    /// 인용문 표식. `indent` 규칙은 `UnorderedList` 와 동일하다.
    BlockQuote {
        indent: u8,
    },
    SpanOpen(Vec<SpanAttr>),
    SpanClose(Option<String>), // None 이면 [/TC], Some(tag) 이면 [/B] 등 개별 닫기
    CodeBlockOpen(Option<String>), // [CD rust]
    CodeBlockClose,            // [/CD]
    Text(String),              // 이스케이프가 반영된 텍스트
    Escaped(String),           // 백틱(`) 이스케이프 문자. 다음 문자를 리터럴로 처리
    Newline,
    Comment(&'a str),
    SoftLineBreak,
    /// 렉서 단계에서 확정된 문법 오류 (`Sprint 2`).
    /// Why: 태그 분류 시점에 검증 가능한 오류(헤더 레벨/색상 값)를
    /// 파서가 첫 토큰에서 곧바로 `ParseError`로 승격할 수 있게 하는 채널.
    Error(ParseError),
}

/// 중첩 깊이 상한 (ADR-S6 §2.1-5).
/// Why: 깊이 폭주로 인한 스택/성능 문제를 막되, 초과분은 평탄화해 파싱을 실패시키지 않는다.
pub const MAX_NEST_DEPTH: u8 = 8;

/// 공백 4개를 1단계로 읽는 관용 규칙 (정본은 탭 1개 = 1단계, ADR-S6 §2.1-1).
pub const INDENT_SPACES_PER_LEVEL: usize = 4;

pub struct Lexer<'a> {
    input: &'a str,
    position: usize,
    in_code_block: bool,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Lexer {
            input,
            position: 0,
            in_code_block: false,
        }
    }

    /// 현재 위치(0-based byte offset)까지의 개행 수로 1-based 줄 번호를 계산한다.
    /// Why: 렉서는 파서처럼 줄 상태를 유지하지 않으므로 오류 토큰 생성 시에만 계산한다.
    fn current_line(&self) -> u32 {
        let upto = self.position.min(self.input.len());
        self.input[..upto].bytes().filter(|&b| b == b'\n').count() as u32 + 1
    }

    pub fn tokenize(&mut self) -> Vec<Token<'a>> {
        let mut tokens = Vec::new();
        while let Some(tok) = self.next_token() {
            tokens.push(tok);
        }
        tokens
    }

    /// 태그류([H1]/[CD]/[TL])·목록 표식의 명세상 유효 조건인 "논리적 라인 시작(선행 공백 허용)" 판정.
    ///
    /// Why: 이 판정을 하위 모듈(목록 표식·표 복원 경로)이 공유해야 게이트 규칙이 갈라지지 않는다
    ///      (ADR-004 G1, L2-2/L2-3 공통 전제).
    fn at_line_start(&self) -> bool {
        let prefix = &self.input[..self.position];
        match prefix.rfind('\n') {
            Some(nl) => prefix[nl + 1..].trim().is_empty(),
            None => prefix.trim().is_empty(),
        }
    }

    fn next_token(&mut self) -> Option<Token<'a>> {
        if self.position >= self.input.len() {
            return None;
        }

        let remaining = &self.input[self.position..];

        // 1. 개행 처리
        if remaining.starts_with('\n') {
            self.position += 1;
            return Some(Token::Newline);
        }

        // 1-1. 코드 블록 내부 특수 처리 (code)
        if self.in_code_block
            && let Some(tok) = self.next_code_block_token()
        {
            return Some(tok);
        }

        // 2. 블록 요소 감지 (엄격한 라인 시작: 인용문/목록/가로줄)
        let is_line_start = self.position == 0 || self.input[..self.position].ends_with('\n');
        let at_line_start = self.at_line_start();

        // 2-1~2-3. 목록·인용 표식 (list) — 라인 시작(선행 공백·탭 허용)에서 유효하다 (§1.5.2).
        if at_line_start && let Some(tok) = self.next_list_marker() {
            return Some(tok);
        }

        // 2-4. 가로줄: [HR], [HZ], [HRZ] (대소문자 무관) 단독 라인
        // Why: 가로줄 게이트는 계약 범위 밖이므로 종전 엄격 판정을 그대로 유지한다.
        if is_line_start {
            let eol = remaining.find('\n').unwrap_or(remaining.len());
            let line_text = remaining[..eol].trim();
            let upper = line_text.to_uppercase();
            if upper == "[HR]" || upper == "[HZ]" || upper == "[HRZ]" {
                self.position += eol;
                return Some(Token::HorizontalRule);
            }
        }

        // 3. 주석: 줄 시작(선행 공백 허용)에서만 `//` 로 시작하는 라인 (D3).
        //    Why: 문장 중간 `//`(예: https://...)를 주석으로 오인해 URL 꼬리를 소실시키던 버그를 막는다.
        if at_line_start && remaining.trim_start().starts_with("//") {
            let lead = remaining.len() - remaining.trim_start().len();
            let after = &remaining[lead..];
            let end_in_after = after.find('\n').unwrap_or(after.len());
            let comment = after[2..end_in_after].trim();
            self.position += lead + end_in_after;
            return Some(Token::Comment(comment));
        }

        // 4. 소프트 줄바꿈 (스페이스 3개 이상)
        if remaining.starts_with("   ") {
            let count = remaining.bytes().take_while(|&b| b == b' ').count();
            self.position += count;
            // Why: 줄 선두 여백은 끊을 앞 내용이 없다. 토큰을 내면 파서가 빈 단락을 만들어
            //      AST 에 명세에 없는 유령 블록이 남는다 (§1.1 선행 공백 허용, L2-6).
            if at_line_start {
                return self.next_token();
            }
            return Some(Token::SoftLineBreak);
        }

        // 5. 태그 파싱 [태그명]
        if remaining.starts_with('[')
            && let Some(close_idx) = remaining.find(']')
        {
            let inner = &remaining[1..close_idx];
            if let Some(tok) = self.parse_tag(inner, close_idx + 1, at_line_start) {
                return Some(tok);
            }
        }

        // 5.5. 이스케이프 백틱 (`) — 다음 문자를 리터럴로 취급 (inline)
        if let Some(tok) = self.next_escape_prefix() {
            return Some(tok);
        }

        // 5.1. WYSIWYG 표(Table) 태그 복원 파싱 (table)
        // 표를 편집할 때 괄호가 잠시 지워져도 표가 유지되도록 함
        if at_line_start && let Some(tok) = self.next_broken_table_tag() {
            return Some(tok);
        }

        // 6. 일반 텍스트 (백틱 이스케이프 지원) — inline
        self.next_text_run()
    }

    /// `[내용]` 태그 하나를 영역별 판정에 위임한다.
    ///
    /// Why(판정 순서가 계약이다): 닫는 태그 → 코드 → 표 → 각주 → 개별 속성 닫기 → 헤더 → 인라인 span.
    ///      이 순서를 바꾸면 `[/TL]`·`[/FN]` 이 개별 속성 닫기로 새어 표/각주가 닫히지 않는다.
    fn parse_tag(
        &mut self,
        inner: &'a str,
        consumed: usize,
        is_line_start: bool,
    ) -> Option<Token<'a>> {
        let trimmed = inner.trim();
        let upper = trimmed.to_uppercase();

        // 닫는 태그 처리: [/TC] 또는 [/] 일괄 리셋 (inline)
        if let Some(tok) = self.parse_bare_span_close(&upper, consumed) {
            return Some(tok);
        }

        // 코드 블록 감지 (라인 시작에서만 유효: §1.3 G1) (code)
        if let Some(tok) =
            self.parse_code_block_open(inner, trimmed, &upper, consumed, is_line_start)
        {
            return Some(tok);
        }

        // 표(Table) 태그 감지 (라인 시작에서만 유효) (table)
        if is_line_start && let Some(tok) = self.parse_table_tag(trimmed, &upper, consumed) {
            return Some(tok);
        }

        // 각주 태그 감지
        if let Some(tok) = self.parse_footnote_tag(trimmed, &upper, consumed) {
            return Some(tok);
        }

        // 개별 속성 닫기 (예: [/B], [/적]) (inline)
        if let Some(tok) = self.parse_attr_span_close(trimmed, consumed) {
            return Some(tok);
        }

        // 헤더 처리 (닫는 태그 없음, [H1] ~ [H6] / 라인 시작에서만 유효: §1.1 G1)
        if let Some(tok) = self.parse_header_tag(inner, &upper, consumed, is_line_start) {
            return Some(tok);
        }

        // 인라인 span (복합 속성) 파싱 (inline)
        self.parse_span_open(trimmed, consumed)
    }

    /// 각주 태그: `[FN]` / `[/FN]` / `[FN 이름]`.
    fn parse_footnote_tag(
        &mut self,
        trimmed: &'a str,
        upper: &str,
        consumed: usize,
    ) -> Option<Token<'a>> {
        if upper == "FN" {
            self.position += consumed;
            return Some(Token::FootnoteOpen(None));
        }
        if upper == "/FN" {
            self.position += consumed;
            return Some(Token::FootnoteClose);
        }
        if upper.starts_with("FN ") {
            let param = trimmed[3..].trim();
            self.position += consumed;
            return Some(Token::FootnoteOpen(Some(param)));
        }
        None
    }

    /// 헤더 여는 태그 판정 — `[H1]`~`[H6]` 만 유효하다 (§1.1 G1).
    ///
    /// - `None` — 헤더 태그가 아님(인라인 span 분기가 이어받는다).
    /// - `Some(Text)` — 문장 중간의 `[H2]` 는 리터럴 텍스트다(L2-3).
    /// - `Some(Error)` — `[H0]`/`[H7]`~`[H9]` 는 명세 위반이므로 즉시 오류 토큰.
    fn parse_header_tag(
        &mut self,
        inner: &str,
        upper: &str,
        consumed: usize,
        is_line_start: bool,
    ) -> Option<Token<'a>> {
        if upper.len() != 2 || !upper.starts_with('H') {
            return None;
        }
        let level = upper.chars().nth(1)?.to_digit(10)?;

        if !is_line_start {
            // Why: 문장 중간 [H2] 는 헤더가 아니라 리터럴 텍스트다 (L2-3, §1.1 G1).
            self.position += consumed;
            return Some(Token::Text(format!("[{}]", inner)));
        }

        if (1..=6).contains(&level) {
            self.position += consumed;
            return Some(Token::HeaderOpen(level as u8));
        }

        // [H0]/[H7]~[H9] — 명세상 헤더 레벨은 1~6. (Sprint 2) 유령 variant를 실검증으로 승격.
        let line = self.current_line();
        self.position += consumed;
        Some(Token::Error(ParseError::InvalidHeaderLevel {
            level: level as u8,
            line,
        }))
    }
}
