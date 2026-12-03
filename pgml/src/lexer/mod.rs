use crate::error::ParseError;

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
    Image { src: String, alt: String },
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
    UnorderedList { indent: u8 },
    /// 순서 있는 목록 표식. `indent` 규칙은 `UnorderedList` 와 동일하다.
    OrderedList { indent: u8 },
    /// 인용문 표식. `indent` 규칙은 `UnorderedList` 와 동일하다.
    BlockQuote { indent: u8 },
    SpanOpen(Vec<SpanAttr>),
    SpanClose(Option<String>), // None 이면 [/TC], Some(tag) 이면 [/B] 등 개별 닫기
    CodeBlockOpen(Option<String>), // [CD rust]
    CodeBlockClose,                 // [/CD]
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

/// 테이블 태그 본문에서 표 이름을 추출한다.
/// 지원 형식: `TAG(이름)` / `TAG(이름` / `TAG:이름` / `TAG;이름`.
/// 주 경로(`parse_tag`)와 resilient 경로(`parse_table_tag_resilient`)가 공유해
/// 두 경로의 구분자 지원을 일치시킨다.
fn extract_table_name(inner: &str) -> Option<String> {
    let trimmed = inner.trim();
    // 1) 괄호 형식 — 닫는 ')' 유실도 관대하게 허용 (WYSIWYG 편집 중 상태)
    if let Some(open) = trimmed.find('(') {
        let end = if trimmed.ends_with(')') {
            trimmed.len() - 1
        } else {
            trimmed.len()
        };
        if open < end {
            return Some(trimmed[open + 1..end].trim().to_string());
        }
    }
    // 2) ':' 구분자
    if let Some(idx) = trimmed.find(':') {
        return Some(trimmed[idx + 1..].trim().to_string());
    }
    // 3) ';' 구분자
    if let Some(idx) = trimmed.find(';') {
        return Some(trimmed[idx + 1..].trim().to_string());
    }
    None
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Lexer { input, position: 0, in_code_block: false }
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

    /// 현재 위치가 속한 라인의 선행 화이트스페이스 깊이를 계산한다.
    ///
    /// Why: 공백 3+ 스킵 규칙이 이미 공백을 일부 소비한 뒤일 수 있으므로 "남은 문자열"이 아니라
    ///      라인 전체 접두부를 기준으로 계산해야 탭/공백 혼용에서도 깊이가 일관된다.
    ///      탭이 1개라도 있으면 탭 개수만 사용한다(탭 우선, §1.5.1).
    fn leading_indent(&self) -> u8 {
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
        let level = if tabs > 0 { tabs } else { spaces / INDENT_SPACES_PER_LEVEL };
        level.min(MAX_NEST_DEPTH as usize) as u8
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

        // 1-1. 코드 블록 내부 특수 처리
        if self.in_code_block {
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
                
                // Why: 코드 블록 내부는 리터럴이다 — 백틱도 이스케이프로 소비하지 않는다 (§1.3 G9, L2-1).
                
                text_buf.push(c);
                idx += 1;
            }

            if !text_buf.is_empty() {
                let consumed_bytes: usize = remaining.chars().take(idx).map(|c| c.len_utf8()).sum();
                self.position += consumed_bytes;
                return Some(Token::Text(text_buf));
            }
        }

        // 2. 블록 요소 감지 (엄격한 라인 시작: 인용문/목록/가로줄)
        let is_line_start = self.position == 0 || self.input[..self.position].ends_with('\n');

        // Why: 태그류([H1]/[CD]/[TL])의 명세상 유효 조건은 "라인 시작(선행 공백 허용)"이다 (ADR-004 G1).
        //      줄 안 앞부분이 모두 공백이면 논리적 라인 시작으로 본다 — L2-2/L2-3 공통 전제.
        let at_line_start = {
            let prefix = &self.input[..self.position];
            match prefix.rfind('\n') {
                Some(nl) => prefix[nl + 1..].trim().is_empty(),
                None => prefix.trim().is_empty(),
            }
        };
        // Why: 목록·인용 표식은 "라인 시작(선행 공백·탭 허용)"에서 유효하다 (§1.5.2, ADR-S6 §2.1-2).
        //      종전에는 엄격한 라인 시작만 인정해 들여쓴 표식이 텍스트로 새어 중첩이 불가능했다.
        if at_line_start {
            let skip = remaining.len() - remaining.trim_start_matches([' ', '\t']).len();
            let marker_src = &remaining[skip..];
            let indent = self.leading_indent();

            // 2-1. 인용문
            if marker_src.starts_with("> ") {
                self.position += skip + 2;
                return Some(Token::BlockQuote { indent });
            }

            // 2-2. 순서 없는 리스트
            if marker_src.starts_with("- ") || marker_src.starts_with("* ") {
                self.position += skip + 2;
                return Some(Token::UnorderedList { indent });
            }

            // 2-3. 순서 있는 리스트 (#. 또는 # )
            if marker_src.starts_with("#. ") {
                self.position += skip + 3;
                return Some(Token::OrderedList { indent });
            }
            if marker_src.starts_with("# ") {
                self.position += skip + 2;
                return Some(Token::OrderedList { indent });
            }
        }

        if is_line_start {
            // 2-4. 가로줄: [HR], [HZ], [HRZ] (대소문자 무관) 단독 라인
            // Why: 가로줄 게이트는 계약 범위 밖이므로 종전 엄격 판정을 그대로 유지한다.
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
            let comment = &after[2..end_in_after].trim();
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
        let mut parsed_tag = None;
        if remaining.starts_with('[')
            && let Some(close_idx) = remaining.find(']') {
                let inner = &remaining[1..close_idx];
                parsed_tag = self.parse_tag(inner, close_idx + 1, at_line_start);
            }
        if let Some(tok) = parsed_tag {
            return Some(tok);
        }

        // 5.5. 이스케이프 백틱 (`) 처리 — 다음 문자를 리터럴로 취급
        if remaining.starts_with('`') {
            let chars: Vec<char> = remaining.chars().collect();
            if chars.len() > 1 {
                let next_char = chars[1];
                let char_len = next_char.len_utf8();
                self.position += 1 + char_len; // 백틱 + escape된 문자 건너뛰기
                return Some(Token::Escaped(next_char.to_string()));
            } else {
                // 문자열 끝의 백틱은 일반 문자로 처리
                self.position += 1;
                return Some(Token::Text("`".to_string()));
            }
        }

        // 5.1 WYSIWYG 표(Table) 태그 복원 파싱
        // 표를 편집할 때 괄호가 잠시 지워져도 표가 유지되도록 함
        if at_line_start {
            let eol = remaining.find('\n').unwrap_or(remaining.len());
            let line_text = remaining[..eol].trim();
            let upper = line_text.to_uppercase();

            // Check if it looks like a malformed table tag
            let is_malformed_table = upper.starts_with("[TL") || upper.starts_with("[TB") || upper.starts_with("[/TL") || upper.starts_with("[/TB")
                || upper.starts_with("TL]") || upper.starts_with("TB]") || upper.starts_with("/TL]") || upper.starts_with("/TB]")
                || upper == "TL" || upper == "TB" || upper == "TBL" || upper == "/TL" || upper == "/TB" || upper == "/TBL"
                || upper.starts_with("TL(") || upper.starts_with("TB(") || upper.starts_with("TBL(")
                || upper.starts_with("TL:") || upper.starts_with("TB:") || upper.starts_with("TBL:")
                || upper.starts_with("TL;") || upper.starts_with("TB;") || upper.starts_with("TBL;");

            if is_malformed_table
                && let Some(tok) = self.parse_table_tag_resilient(line_text, eol) {
                    return Some(tok);
                }
        }


        // 6. 일반 텍스트 (백틱 이스케이프 지원)
        let mut text_buf = String::new();
        let mut idx = 0;
        let chars: Vec<char> = remaining.chars().collect();

        while idx < chars.len() {
            let c = chars[idx];

            // 이스케이프 백틱 (`)
            if c == '`' {
                if idx + 1 < chars.len() {
                    // 백틱 다음 문자 그대로 수집
                    text_buf.push(chars[idx + 1]);
                    idx += 2;
                } else {
                    // 문자열 끝의 백틱은 그냥 수집
                    text_buf.push('`');
                    idx += 1;
                }
                continue;
            }

            // 태그 시작이나 개행을 만나면 텍스트 수집 종료.
            // Why: `//`는 더 이상 텍스트를 끊지 않는다 — 주석은 줄 시작에서만 처리되므로(D3)
            //      문장 중간의 `//`(URL 등)은 리터럴 텍스트로 보존된다.
            if c == '[' || c == '\n' {
                break;
            }

            text_buf.push(c);
            idx += 1;
        }

        if !text_buf.is_empty() {
            // 소비한 바이트 크기만큼 position 증가
            let consumed_bytes: usize = remaining.chars().take(idx).map(|c| c.len_utf8()).sum();
            self.position += consumed_bytes;
            return Some(Token::Text(text_buf));
        }

        // 무한 루프 방지를 위해 최소 1글자 강제 소비
        if let Some(first_char) = remaining.chars().next() {
            self.position += first_char.len_utf8();
            return Some(Token::Text(first_char.to_string()));
        }

        None
    }

    fn parse_tag(&mut self, inner: &'a str, consumed: usize, is_line_start: bool) -> Option<Token<'a>> {
        let trimmed = inner.trim();
        let upper = trimmed.to_uppercase();

        // ── 닫는 태그 처리: [/TC] 또는 [/] 일괄 리셋 ─────────────────────────
        if upper == "/TC" || upper == "/" {
            self.position += consumed;
            return Some(Token::SpanClose(None));
        }

        // ── 코드 블록 감지 (라인 시작에서만 유효: §1.3 G1) ────────────────
        if upper.starts_with("CD ") || upper == "CD" {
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
            return Some(Token::CodeBlockOpen(lang));
        }

        // ── 표(Table) 태그 감지 (라인 시작에서만 유효) ──────────────────────
        if is_line_start {
            if upper == "TL" || upper == "TB" || upper == "TBL" ||
               upper.starts_with("TL(") || upper.starts_with("TB(") || upper.starts_with("TBL(") ||
               upper.starts_with("TL:") || upper.starts_with("TB:") || upper.starts_with("TBL:") ||
               upper.starts_with("TL;") || upper.starts_with("TB;") || upper.starts_with("TBL;") {
                let name = extract_table_name(trimmed);
                self.position += consumed;
                return Some(Token::TableOpen(name));
            }

            if upper == "/TL" || upper == "/TB" || upper == "/TBL" {
                self.position += consumed;
                return Some(Token::TableClose);
            }
        }

        // ── 각주 태그 감지 ───────────────────────────────────────────────
        if upper == "FN" {
            self.position += consumed;
            return Some(Token::FootnoteOpen(None));
        }
        if upper == "/FN" {
            self.position += consumed;
            return Some(Token::FootnoteClose);
        }
        if upper.starts_with("FN ") {
            let param = &trimmed[3..].trim();
            self.position += consumed;
            return Some(Token::FootnoteOpen(Some(param)));
        }

        // ── 개별 속성 닫기 (예: [/B], [/적]) ────────────────────────────────────
        if let Some(close_attr) = trimmed.strip_prefix('/') {
            let attr_upper = close_attr.trim().to_uppercase();
            let tag_name = match attr_upper.as_str() {
                "B" | "굵게" => "B".to_string(),
                "I" | "기울임" => "I".to_string(),
                "UL" | "밑줄" | "U" => "UL".to_string(),
                "CL" | "가운뎃줄" => "CL".to_string(),
                "HL" | "강조" => "HL".to_string(),
                _ => attr_upper,
            };
            self.position += consumed;
            return Some(Token::SpanClose(Some(tag_name)));
        }

        // ── 헤더 처리 (닫는 태그 없음, [H1] ~ [H6] / 라인 시작에서만 유효: §1.1 G1) ──
        if upper.len() == 2
            && upper.starts_with('H')
            && let Some(digit_char) = upper.chars().nth(1)
            && let Some(level) = digit_char.to_digit(10)
        {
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
            return Some(Token::Error(ParseError::InvalidHeaderLevel { level: level as u8, line }));
        }

        // ── 인라인 span (복합 속성) 파싱 ──────────────────────────────────────
        // 괄호 중첩을 고려하여 바깥쪽 공백/쉼표로 나누는 파서
        let mut parts = Vec::new();
        let mut start = 0;
        let mut in_parens = 0;
        let mut in_c_equals = false;
        let chars: Vec<char> = trimmed.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '(' {
                in_parens += 1;
                i += 1;
            } else if c == ')' {
                if in_parens > 0 { in_parens -= 1; }
                i += 1;
            } else if i + 2 <= chars.len() && (chars[i].eq_ignore_ascii_case(&'C') && chars[i+1] == '=') {
                in_c_equals = true;
                i += 2;
            } else if (c == ' ' || c == ',' || c == '\t' || c == '\n' || c == '\r') && in_parens == 0 {
                let mut should_split = true;
                if in_c_equals {
                    let mut next_start = i + 1;
                    while next_start < chars.len() && (chars[next_start] == ' ' || chars[next_start] == ',' || chars[next_start] == '\t' || chars[next_start] == '\n' || chars[next_start] == '\r') {
                        next_start += 1;
                    }
                    let mut next_end = next_start;
                    while next_end < chars.len() && chars[next_end] != ' ' && chars[next_end] != ',' && chars[next_end] != '\t' && chars[next_end] != '\n' && chars[next_end] != '\r' && chars[next_end] != '(' && chars[next_end] != '=' {
                        next_end += 1;
                    }
                    if next_end < chars.len() && (chars[next_end] == '(' || chars[next_end] == '=') {
                        next_end += 1;
                    }
                    if next_start < next_end {
                        let next_word: String = chars[next_start..next_end].iter().collect();
                        let next_word_upper = next_word.to_uppercase();
                        match next_word_upper.as_str() {
                            "B" | "굵게" | "I" | "기울임" | "UL" | "밑줄" | "U" | "CL" | "가운뎃줄" | "HL" | "강조" | "C" | "RGB(" | "HEX(" | "C(" | "C=" => {
                                should_split = true;
                                in_c_equals = false;
                            }
                            _ => {
                                should_split = false;
                            }
                        }
                    } else {
                        should_split = true;
                    }
                }
                
                if should_split {
                    let segment: String = chars[start..i].iter().collect();
                    let seg_trimmed = segment.trim();
                    if !seg_trimmed.is_empty() {
                        parts.push(seg_trimmed.to_string());
                    }
                    start = i + 1;
                }
                i += 1;
            } else {
                i += 1;
            }
        }
        if start < chars.len() {
            let segment: String = chars[start..].iter().collect();
            let seg_trimmed = segment.trim();
            if !seg_trimmed.is_empty() {
                parts.push(seg_trimmed.to_string());
            }
        }

        let mut attrs = Vec::new();
        for part in &parts {
            let part_upper = part.to_uppercase();

            // 1. 기본 스타일
            match part_upper.as_str() {
                "B" | "굵게" => {
                    attrs.push(SpanAttr::Bold);
                    continue;
                }
                "I" | "기울임" => {
                    attrs.push(SpanAttr::Italic);
                    continue;
                }
                "UL" | "밑줄" | "U" => {
                    attrs.push(SpanAttr::Underline);
                    continue;
                }
                "CL" | "가운뎃줄" => {
                    attrs.push(SpanAttr::Strikethrough);
                    continue;
                }
                "HL" | "강조" => {
                    attrs.push(SpanAttr::Highlight);
                    continue;
                }
                "C" => {
                    attrs.push(SpanAttr::Color(ColorVal::Named("".to_string())));
                    continue;
                }
                _ => {}
            }

            // 2. 색상 파싱: C=색상명, C=#HEX, C(...) 등
            match self.parse_color_attr(part) {
                Ok(Some(color_val)) => {
                    attrs.push(SpanAttr::Color(Self::normalize_color(color_val)));
                    continue;
                }
                Ok(None) => {}
                Err(()) => {
                    // (Sprint 2) 구조적 색상 명세(C=/RGB()/HEX()/C())가 있으나 값이 잘못됨.
                    let line = self.current_line();
                    self.position += consumed;
                    return Some(Token::Error(ParseError::InvalidColorValue {
                        value: part.to_string(),
                        line,
                    }));
                }
            }

            // 3. 그 외의 단어는 사용자 정의 스타일(SpanAttr::Color(Named)) 혹은 일단 무시하거나 커스텀 색상으로 간주
            attrs.push(SpanAttr::Color(Self::normalize_color(ColorVal::Named(part.to_string()))));
        }

        if !attrs.is_empty() {
            self.position += consumed;
            return Some(Token::SpanOpen(attrs));
        }

        None
    }

    /// 색상명을 소문자로 정규화한다.
    ///
    /// Why: ADR-004 G8 은 내부 표현을 소문자로 규정한다(`[C=Red]` → `red`).
    ///      대문자로 남기면 명세·구현·테스트가 어긋난다 (L2-4).
    fn normalize_color(val: ColorVal) -> ColorVal {
        match val {
            ColorVal::Named(name) => ColorVal::Named(name.trim().to_lowercase()),
            other => other,
        }
    }

    /// 색상 파라미터 파싱 유틸리티.
    ///
    /// - `Ok(Some(val))` — 유효한 색상 명세.
    /// - `Ok(None)`     — 색상 명세가 아님(호출자가 사용자 정의 색상명으로 처리).
    /// - `Err(())`      — 구조적 색상 명세(C=/RGB()/HEX()/C())이지만 값이 잘못됨.
    ///   (Sprint 2) 유령이던 `InvalidColorValue`를 실검증으로 승격.
    fn parse_color_attr(&self, s: &str) -> Result<Option<ColorVal>, ()> {
        let upper = s.to_uppercase();

        // 1. C=값
        if let Some(rest) = upper.strip_prefix("C=") {
            let mut val_str = rest.trim();
            if val_str.is_empty() {
                return Ok(Some(ColorVal::Named(String::new())));
            }
            if val_str.starts_with('(') && val_str.ends_with(')') {
                val_str = val_str[1..val_str.len() - 1].trim();
                if val_str.is_empty() {
                    return Ok(Some(ColorVal::Named(String::new())));
                }
            }
            let nums = Self::split_color_numbers(val_str);
            return Self::classify_color_numbers(&nums, val_str);
        }

        // 2. RGB(값)
        if upper.starts_with("RGB(") && upper.ends_with(')') {
            let inner = s[4..s.len() - 1].trim();
            let nums = Self::split_color_numbers(inner);
            if nums.len() == 3 {
                return Self::classify_color_numbers(&nums, inner);
            }
            return Err(()); // RGB(...)로 시작했으나 숫자 3개가 아님
        }

        // 3. HEX(값)
        if upper.starts_with("HEX(") && upper.ends_with(')') {
            let inner = s[4..s.len() - 1].trim();
            let body = inner.strip_prefix('#').unwrap_or(inner);
            if Self::is_hex_color(body) {
                return Ok(Some(ColorVal::Hex(format!("#{}", body.to_uppercase()))));
            }
            return Err(());
        }

        // 4. C(값)
        if upper.starts_with("C(") && upper.ends_with(')') {
            let inner = s[2..s.len() - 1].trim();
            if inner.is_empty() {
                return Ok(Some(ColorVal::Named(String::new())));
            }
            let nums = Self::split_color_numbers(inner);
            return Self::classify_color_numbers(&nums, inner);
        }

        Ok(None)
    }

    /// 색상 파라미터에서 숫자/토큰을 분리한다 (쉼표 또는 공백 기준).
    fn split_color_numbers(s: &str) -> Vec<&str> {
        s.split(|c: char| c == ',' || c.is_whitespace())
            .filter(|item| !item.is_empty())
            .collect()
    }

    /// 색상 숫자 목록을 RGB/CMYK/HEX/Named 로 분류한다.
    /// 정수지만 0~255를 벗어나면 구조 오류(`Err`), 정수가 아니면 사용자 정의 색상명으로 처리한다.
    fn classify_color_numbers(nums: &[&str], raw: &str) -> Result<Option<ColorVal>, ()> {
        match nums.len() {
            3 => {
                let mut vals = Vec::with_capacity(3);
                for n in nums {
                    match n.parse::<u8>() {
                        Ok(v) => vals.push(v),
                        Err(_) if Self::is_integer_like(n) => return Err(()),
                        Err(_) => return Ok(Some(ColorVal::Named(raw.to_string()))),
                    }
                }
                Ok(Some(ColorVal::Rgb(vals[0], vals[1], vals[2])))
            }
            4 => {
                let mut vals = Vec::with_capacity(4);
                for n in nums {
                    match n.parse::<u8>() {
                        Ok(v) => vals.push(v),
                        Err(_) if Self::is_integer_like(n) => return Err(()),
                        Err(_) => return Ok(Some(ColorVal::Named(raw.to_string()))),
                    }
                }
                Ok(Some(ColorVal::Cmyk(vals[0], vals[1], vals[2], vals[3])))
            }
            1 => {
                let v = nums[0];
                let body = v.strip_prefix('#').unwrap_or(v);
                if v.starts_with('#') {
                    if Self::is_hex_color(body) {
                        Ok(Some(ColorVal::Hex(format!("#{}", body.to_uppercase()))))
                    } else {
                        Err(())
                    }
                } else if Self::is_hex_color(body) {
                    Ok(Some(ColorVal::Hex(format!("#{}", body.to_uppercase()))))
                } else {
                    Ok(Some(ColorVal::Named(raw.to_string())))
                }
            }
            _ => Ok(Some(ColorVal::Named(raw.to_string()))),
        }
    }

    /// 3자리 또는 6자리 16진수 문자열인지 검사한다.
    fn is_hex_color(body: &str) -> bool {
        (body.len() == 3 || body.len() == 6) && body.chars().all(|c| c.is_ascii_hexdigit())
    }

    /// 순수 ASCII 숫자로만 구성되었는지(범위 초과 판별용).
    fn is_integer_like(s: &str) -> bool {
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
    }

    /// WYSIWYG 편집 중에 괄호가 떨어져나간 Table 태그도 유연하게 잡아내기 위한 파서
    fn parse_table_tag_resilient(&mut self, line_text: &'a str, consumed: usize) -> Option<Token<'a>> {
        let mut inner = line_text.trim();
        if inner.starts_with('[') {
            inner = &inner[1..];
        }
        if inner.ends_with(']') {
            inner = &inner[..inner.len() - 1];
        }
        inner = inner.trim();
        let upper = inner.to_uppercase();

        if upper == "TL" || upper == "TB" || upper == "TBL"
            || upper.starts_with("TL(") || upper.starts_with("TB(") || upper.starts_with("TBL(")
            || upper.starts_with("TL:") || upper.starts_with("TB:") || upper.starts_with("TBL:")
            || upper.starts_with("TL;") || upper.starts_with("TB;") || upper.starts_with("TBL;") {
            let name = extract_table_name(inner);
            self.position += consumed;
            return Some(Token::TableOpen(name));
        }

        if upper == "/TL" || upper == "/TB" || upper == "/TBL" {
            self.position += consumed;
            return Some(Token::TableClose);
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_headers() {
        let mut lexer = Lexer::new("[H1] Header One\n[H2] Sub Header");
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0], Token::HeaderOpen(1));
        assert!(tokens.contains(&Token::HeaderOpen(2)));
    }

    #[test]
    fn test_horizontal_rules() {
        let mut lexer = Lexer::new("[HR]\n[hz]\nnot rule [HRZ]\n[hrz]");
        let tokens = lexer.tokenize();
        let hr_tokens: Vec<_> = tokens.iter().filter(|t| matches!(t, Token::HorizontalRule)).collect();
        assert_eq!(hr_tokens.len(), 3);
        
        // "not rule [HRZ]" 부분에는 HorizontalRule이 없어야 함 (일반 텍스트로 처리됨)
        let has_not_rule = tokens.iter().any(|t| {
            if let Token::Text(text) = t {
                text.contains("not rule [HRZ]") || text.contains("not rule")
            } else {
                false
            }
        });
        assert!(has_not_rule);
    }

    #[test]
    fn test_comment_only_at_line_start_and_url_preserved() {
        // Why: 문장 중간 `//`(예: URL)는 텍스트로 보존되고, 줄 시작(선행 공백 허용) `//`만 주석이어야 한다 (D3).
        let mut lexer = Lexer::new(
            "visit https://example.org/a now\n// real comment\n   // indented comment",
        );
        let tokens = lexer.tokenize();

        let joined_text: String = tokens
            .iter()
            .filter_map(|t| if let Token::Text(s) = t { Some(s.as_str()) } else { None })
            .collect();
        assert!(
            joined_text.contains("https://example.org/a"),
            "URL must be preserved in text, got {:?}",
            joined_text
        );

        let comments: Vec<_> = tokens
            .iter()
            .filter(|t| matches!(t, Token::Comment(_)))
            .collect();
        assert_eq!(comments.len(), 2, "comments={:?}", comments);
    }

    #[test]
    fn test_code_block_comment_not_stripped() {
        // 코드 블록 내부의 `//`는 리터럴로 유지되고 주석 토큰이 생기지 않는다.
        let mut lexer = Lexer::new("[CD rust]\n// not a comment\n[/CD]");
        let tokens = lexer.tokenize();
        assert!(tokens.iter().all(|t| !matches!(t, Token::Comment(_))));
        let joined: String = tokens
            .iter()
            .filter_map(|t| if let Token::Text(s) = t { Some(s.as_str()) } else { None })
            .collect();
        assert!(joined.contains("// not a comment"), "joined={:?}", joined);
    }

    #[test]
    fn test_lists_and_quotes() {
        let mut lexer = Lexer::new("> quote\n- list1\n* list2\n#. order1\n# order2");
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0], Token::BlockQuote { indent: 0 });
        assert_eq!(tokens[1], Token::Text("quote".to_string()));
        assert_eq!(tokens[3], Token::UnorderedList { indent: 0 });
        assert_eq!(tokens[4], Token::Text("list1".to_string()));
        assert_eq!(tokens[6], Token::UnorderedList { indent: 0 });
        assert_eq!(tokens[7], Token::Text("list2".to_string()));
        assert_eq!(tokens[9], Token::OrderedList { indent: 0 });
        assert_eq!(tokens[10], Token::Text("order1".to_string()));
        assert_eq!(tokens[12], Token::OrderedList { indent: 0 });
        assert_eq!(tokens[13], Token::Text("order2".to_string()));
    }

    /// 표식 토큰의 indent 만 순서대로 추출한다 (Sprint 6 중첩 검증용).
    fn marker_indents(tokens: &[Token<'_>]) -> Vec<u8> {
        tokens
            .iter()
            .filter_map(|t| match t {
                Token::UnorderedList { indent }
                | Token::OrderedList { indent }
                | Token::BlockQuote { indent } => Some(*indent),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn s6_indent_tab_is_level_and_four_spaces_is_level() {
        // 탭 1개 = 1단계 정본, 공백 4개 = 1단계 관용, 1~3 공백은 단계 미달(깊이 0).
        let mut lexer = Lexer::new("- a\n\t- b\n    - c\n  - d");
        let tokens = lexer.tokenize();
        assert_eq!(marker_indents(&tokens), vec![0, 1, 1, 0]);
    }

    #[test]
    fn s6_mixed_indent_prefers_tabs() {
        // Why: §1.5.1 — 탭이 1개라도 있으면 탭 개수만 깊이로 쓰고 공백은 무시한다.
        let mut lexer = Lexer::new("\t\t  - x");
        assert_eq!(marker_indents(&lexer.tokenize()), vec![2]);
    }

    #[test]
    fn s6_indent_is_clamped_to_max_depth() {
        // Why: §1.5.5 — 깊이 초과는 파싱 실패가 아니라 평탄화다.
        let line = format!("{}- deep", "\t".repeat(12));
        let mut lexer = Lexer::new(&line);
        assert_eq!(marker_indents(&lexer.tokenize()), vec![super::MAX_NEST_DEPTH]);
    }

    #[test]
    fn s6_ordered_and_quote_markers_carry_indent() {
        let mut lexer = Lexer::new("#. a\n\t#. b\n> q\n\t> q2");
        assert_eq!(marker_indents(&lexer.tokenize()), vec![0, 1, 0, 1]);
    }

    #[test]
    fn test_escape_character() {
        let mut lexer = Lexer::new("`[B] this is not bold");
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0], Token::Escaped("[".to_string()));
        assert_eq!(tokens[1], Token::Text("B] this is not bold".to_string()));
    }

    #[test]
    fn test_complex_spans() {
        let mut lexer = Lexer::new("[B, I, UL] text [/TC]");
        let tokens = lexer.tokenize();
        assert!(matches!(tokens[0], Token::SpanOpen(_)));
        if let Token::SpanOpen(attrs) = &tokens[0] {
            assert_eq!(attrs.len(), 3);
            assert_eq!(attrs[0], SpanAttr::Bold);
            assert_eq!(attrs[1], SpanAttr::Italic);
            assert_eq!(attrs[2], SpanAttr::Underline);
        }
        assert_eq!(*tokens.last().unwrap(), Token::SpanClose(None));
    }

    #[test]
    fn test_colors() {
        let mut lexer = Lexer::new("[C=red] [C(#FF0000)] [C(255,0,0)] [C(0,100,100,0)] [RGB(255 \t 120,0)] [HEX(AABBCC)] [c=128, 128 \t 128] [c=(128, 128, 128)]");
        let tokens = lexer.tokenize();
        
        // Named — 내부 표현은 소문자로 정규화된다 (ADR-004 G8).
        if let Token::SpanOpen(attrs) = &tokens[0] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Named("red".to_string())));
        }
        // Hex
        if let Token::SpanOpen(attrs) = &tokens[2] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Hex("#FF0000".to_string())));
        }
        // RGB
        if let Token::SpanOpen(attrs) = &tokens[4] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Rgb(255, 0, 0)));
        }
        // CMYK
        if let Token::SpanOpen(attrs) = &tokens[6] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Cmyk(0, 100, 100, 0)));
        }
        // RGB New Format
        if let Token::SpanOpen(attrs) = &tokens[8] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Rgb(255, 120, 0)));
        }
        // HEX New Format
        if let Token::SpanOpen(attrs) = &tokens[10] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Hex("#AABBCC".to_string())));
        }
        // Equal Rgb 1
        if let Token::SpanOpen(attrs) = &tokens[12] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Rgb(128, 128, 128)));
        }
        // Equal Rgb 2
        if let Token::SpanOpen(attrs) = &tokens[14] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Rgb(128, 128, 128)));
        }
    }

    #[test]
    fn test_underline_u() {
        let mut lexer = Lexer::new("[U] underlined text [/U]");
        let tokens = lexer.tokenize();
        assert!(matches!(tokens[0], Token::SpanOpen(_)));
        if let Token::SpanOpen(attrs) = &tokens[0] {
            assert_eq!(attrs[0], SpanAttr::Underline);
        }
        assert_eq!(tokens[2], Token::SpanClose(Some("UL".to_string())));
    }

    #[test]
    fn test_code_block() {
        let mut lexer = Lexer::new("[CD rust]\nfn main() {\n    `[B] this is not bold\n}\n[/CD]");
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0], Token::CodeBlockOpen(Some("rust".to_string())));
        assert_eq!(tokens[1], Token::Newline);
        assert_eq!(tokens[2], Token::Text("fn main() {".to_string()));
        assert_eq!(tokens[3], Token::Newline);
        assert_eq!(tokens[4], Token::Text("    `[B] this is not bold".to_string()));
        assert_eq!(tokens[5], Token::Newline);
        assert_eq!(tokens[6], Token::Text("}".to_string()));
        assert_eq!(tokens[7], Token::Newline);
        assert_eq!(tokens[8], Token::CodeBlockClose);
    }

    #[test]
    fn test_table_open_tags() {
        // 각 태그는 라인 시작에서만 인식됨
        let mut lexer = Lexer::new("[TL]\n[TBL(이름)]\n[TB]");
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0], Token::TableOpen(None));
        assert_eq!(tokens[2], Token::TableOpen(Some("이름".to_string())));
        assert_eq!(tokens[4], Token::TableOpen(None));
        
        // 각 닫는 태그도 라인 시작에서만 인식됨
        let mut lexer_close = Lexer::new("[/TL]\n[/TBL]\n[/TB]");
        let tokens_close = lexer_close.tokenize();
        assert_eq!(tokens_close[0], Token::TableClose);
        assert_eq!(tokens_close[2], Token::TableClose);
        assert_eq!(tokens_close[4], Token::TableClose);
    }

    #[test]
    fn test_table_open_tags_with_colon_and_semicolon() {
        // 주 경로: [TL:이름], [TBL;제목] 형태도 표 열기 태그로 인식
        let mut lexer = Lexer::new("[TL:이름]\n[TBL;제목]\n[TB:Name]");
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0], Token::TableOpen(Some("이름".to_string())));
        assert_eq!(tokens[2], Token::TableOpen(Some("제목".to_string())));
        assert_eq!(tokens[4], Token::TableOpen(Some("Name".to_string())));

        // resilient 경로: 닫는 대괄호 ']'가 유실된 편집 중 상태에서도 이름 추출
        let mut resilient = Lexer::new("[TL:이름\n[TBL;제목");
        let r_tokens = resilient.tokenize();
        assert_eq!(r_tokens[0], Token::TableOpen(Some("이름".to_string())));
        assert_eq!(r_tokens[1], Token::Newline);
        assert_eq!(r_tokens[2], Token::TableOpen(Some("제목".to_string())));
    }

    #[test]
    fn test_table_open_tags_inline_not_recognized() {
        // 인라인 [TL]은 테이블 태그로 인식되지 않고 일반 SpanOpen으로 처리되어야 함
        let mut lexer = Lexer::new("text [TL] more");
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0], Token::Text("text ".to_string()));
        // [TL]이 인라인이므로 SpanOpen (또는 Color(Named))으로 처리됨
        assert!(matches!(tokens[1], Token::SpanOpen(_)));
        
        // 라인 시작의 [TL]은 여전히 TableOpen으로 인식
        let mut lexer2 = Lexer::new("[TL]\ntext");
        let tokens2 = lexer2.tokenize();
        assert_eq!(tokens2[0], Token::TableOpen(None));
    }

    #[test]
    fn test_empty_and_standalone_colors() {
        let mut lexer = Lexer::new("[C] [C=] [C()] [B C]");
        let tokens = lexer.tokenize();
        
        // Standalone [C]
        if let Token::SpanOpen(attrs) = &tokens[0] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Named("".to_string())));
        }
        // [C=]
        if let Token::SpanOpen(attrs) = &tokens[2] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Named("".to_string())));
        }
        // [C()]
        if let Token::SpanOpen(attrs) = &tokens[4] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Named("".to_string())));
        }
        // [B C] compound
        if let Token::SpanOpen(attrs) = &tokens[6] {
            assert_eq!(attrs[0], SpanAttr::Bold);
            assert_eq!(attrs[1], SpanAttr::Color(ColorVal::Named("".to_string())));
        }
    }

    #[test]
    fn l2_1_code_block_backtick_is_literal() {
        // Why: §1.3 G9 / §2.8 — 코드 블록 내부는 리터럴이다. 백틱도 이스케이프로 소비되어서는 안 된다.
        //      종전에는 백틱 2개가 소거되어 저장 시 사용자 코드가 변형되었다.
        let mut lexer = Lexer::new("[CD]\nlet s = `[B]`;\n[/CD]");
        let tokens = lexer.tokenize();
        assert_eq!(tokens[2], Token::Text("let s = `[B]`;".to_string()));
    }

    #[test]
    fn l2_2_inline_code_block_tag_is_literal_text() {
        // Why: §1.3 G1 — [CD] 여는 태그는 라인 시작(선행 공백 허용)에서만 유효하다.
        //      종전에는 문장 중간 [CD] 도 코드 블록으로 열려 문서 전체가 UnclosedTag 로 실패했다.
        let mut lexer = Lexer::new("코드 시작 [CD] 는 리터럴");
        let tokens = lexer.tokenize();
        assert!(!tokens.iter().any(|t| matches!(t, Token::CodeBlockOpen(_))));
        assert!(tokens.iter().any(|t| *t == Token::Text("[CD]".to_string())));

        // 선행 공백이 있는 라인 시작 [CD] 는 여전히 코드 블록으로 인식돼야 한다 (회귀 방지).
        let mut indented = Lexer::new("   [CD]\ncode\n[/CD]");
        assert_eq!(indented.tokenize()[0], Token::CodeBlockOpen(None));
    }

    #[test]
    fn l2_3_inline_header_tag_is_literal_text() {
        // Why: §1.1 G1 — 헤더 태그는 라인 시작(선행 공백 허용)에서만 유효하다.
        //      종전에는 문장 중간 [H2] 가 헤더 블록으로 승격되어 한 줄이 두 블록으로 쪼개졌다.
        let mut lexer = Lexer::new("문장 중간 [H2] 는 리터럴");
        let tokens = lexer.tokenize();
        assert!(!tokens.iter().any(|t| matches!(t, Token::HeaderOpen(_))));
        assert!(tokens.iter().any(|t| *t == Token::Text("[H2]".to_string())));

        // 선행 공백 라인 시작 헤더는 여전히 유효해야 한다 (회귀 방지).
        let mut indented = Lexer::new("   [H3] 들여쓴 헤더");
        assert_eq!(indented.tokenize()[0], Token::HeaderOpen(3));
    }

    #[test]
    fn l2_4_color_name_is_lowercased() {
        // Why: §2.6 G8 — 색상명은 대소문자를 구분하지 않으며 내부 표현은 소문자로 정규화한다.
        //      종전에는 [C=Red] 가 Named("RED") 로 남고, 렉서 테스트가 그 위반을 고정하고 있었다.
        let mut lexer = Lexer::new("[C=Red]텍스트[/TC]");
        let tokens = lexer.tokenize();
        if let Token::SpanOpen(attrs) = &tokens[0] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Named("red".to_string())));
        } else {
            panic!("첫 토큰은 SpanOpen 이어야 한다");
        }

        // 사용자 정의 색상명도 동일 규칙으로 소문자 정규화된다.
        let mut custom = Lexer::new("[MyColor]텍스트[/TC]");
        let custom_tokens = custom.tokenize();
        if let Token::SpanOpen(attrs) = &custom_tokens[0] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Named("mycolor".to_string())));
        } else {
            panic!("첫 토큰은 SpanOpen 이어야 한다");
        }
    }
}

