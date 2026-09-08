use std::str::FromStr;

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
    UnorderedList,
    OrderedList,
    BlockQuote,
    SpanOpen(Vec<SpanAttr>),
    SpanClose(Option<String>), // None 이면 [/TC], Some(tag) 이면 [/B] 등 개별 닫기
    CodeBlockOpen(Option<String>), // [CD rust]
    CodeBlockClose,                 // [/CD]
    Text(String),              // 이스케이프가 반영된 텍스트
    Escaped(String),           // 백틱(`) 이스케이프 문자. 다음 문자를 리터럴로 처리
    Newline,
    Comment(&'a str),
    SoftLineBreak,
}

pub struct Lexer<'a> {
    input: &'a str,
    position: usize,
    in_code_block: bool,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Lexer { input, position: 0, in_code_block: false }
    }

    pub fn tokenize(&mut self) -> Vec<Token<'a>> {
        let mut tokens = Vec::new();
        while let Some(tok) = self.next_token() {
            tokens.push(tok);
        }
        tokens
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
                
                // 이스케이프 백틱 (`) 처리
                if c == '`' {
                    if idx + 1 < chars.len() {
                        text_buf.push(chars[idx + 1]);
                        idx += 2;
                    } else {
                        text_buf.push('`');
                        idx += 1;
                    }
                    continue;
                }
                
                text_buf.push(c);
                idx += 1;
            }

            if !text_buf.is_empty() {
                let consumed_bytes: usize = remaining.chars().take(idx).map(|c| c.len_utf8()).sum();
                self.position += consumed_bytes;
                return Some(Token::Text(text_buf));
            }
        }

        // 2. 블록 요소 감지 (라인 시작인 경우)
        let is_line_start = self.position == 0 || self.input[..self.position].ends_with('\n');
        if is_line_start {
            // 2-1. 인용문
            if remaining.starts_with("> ") {
                self.position += 2;
                return Some(Token::BlockQuote);
            }

            // 2-2. 순서 없는 리스트
            if remaining.starts_with("- ") {
                self.position += 2;
                return Some(Token::UnorderedList);
            }
            if remaining.starts_with("* ") {
                self.position += 2;
                return Some(Token::UnorderedList);
            }

            // 2-3. 순서 있는 리스트 (#. 또는 # )
            if remaining.starts_with("#. ") {
                self.position += 3;
                return Some(Token::OrderedList);
            }
            if remaining.starts_with("# ") {
                self.position += 2;
                return Some(Token::OrderedList);
            }

            // 2-4. 가로줄: [HR], [HZ], [HRZ] (대소문자 무관) 단독 라인
            let eol = remaining.find('\n').unwrap_or(remaining.len());
            let line_text = remaining[..eol].trim();
            let upper = line_text.to_uppercase();
            if upper == "[HR]" || upper == "[HZ]" || upper == "[HRZ]" {
                self.position += eol;
                return Some(Token::HorizontalRule);
            }
        }

        // 3. 주석: // 로 시작하는 라인
        if remaining.starts_with("//") {
            let end = remaining.find('\n').unwrap_or(remaining.len());
            let comment = &remaining[2..end].trim();
            self.position += end;
            return Some(Token::Comment(comment));
        }

        // 4. 소프트 줄바꿈 (스페이스 3개 이상)
        if remaining.starts_with("   ") {
            let count = remaining.bytes().take_while(|&b| b == b' ').count();
            self.position += count;
            return Some(Token::SoftLineBreak);
        }

        // 5. 태그 파싱 [태그명]
        let mut parsed_tag = None;
        if remaining.starts_with('[')
            && let Some(close_idx) = remaining.find(']') {
                let inner = &remaining[1..close_idx];
                parsed_tag = self.parse_tag(inner, close_idx + 1, is_line_start);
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
        let is_line_start = self.position == 0 || self.input[..self.position].ends_with('\n');
        if is_line_start {
            let eol = remaining.find('\n').unwrap_or(remaining.len());
            let line_text = remaining[..eol].trim();
            let upper = line_text.to_uppercase();
            
            // Check if it looks like a malformed table tag
            let is_malformed_table = upper.starts_with("[TL") || upper.starts_with("[TB") || upper.starts_with("[/TL") || upper.starts_with("[/TB")
                || upper.starts_with("TL]") || upper.starts_with("TB]") || upper.starts_with("/TL]") || upper.starts_with("/TB]")
                || upper == "TL" || upper == "TB" || upper == "TBL" || upper == "/TL" || upper == "/TB" || upper == "/TBL"
                || upper.starts_with("TL(") || upper.starts_with("TB(") || upper.starts_with("TBL(");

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

            // 태그 시작이나 개행, 주석 시작을 만나면 텍스트 수집 종료
            if c == '[' || c == '\n' {
                break;
            }
            if c == '/' && idx + 1 < chars.len() && chars[idx + 1] == '/' {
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

        // ── 코드 블록 감지 ───────────────────────────────────────────────
        if upper.starts_with("CD ") || upper == "CD" {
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
                let name = if trimmed.contains('(') && trimmed.ends_with(')') {
                    let start_idx = trimmed.find('(').unwrap();
                    Some(trimmed[start_idx + 1..trimmed.len() - 1].trim().to_string())
                } else if let Some(col_idx) = trimmed.find(':') {
                    Some(trimmed[col_idx + 1..].trim().to_string())
                } else if let Some(semi_idx) = trimmed.find(';') {
                    Some(trimmed[semi_idx + 1..].trim().to_string())
                } else {
                    None
                };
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

        // ── 헤더 처리 (닫는 태그 없음, [H1] ~ [H6]) ───────────────────────────
        if upper.len() == 2 && upper.starts_with('H')
            && let Some(digit_char) = upper.chars().nth(1)
                && let Some(level) = digit_char.to_digit(10)
                    && (1..=6).contains(&level) {
                        self.position += consumed;
                        return Some(Token::HeaderOpen(level as u8));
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
            if let Some(color_val) = self.parse_color_attr(part) {
                attrs.push(SpanAttr::Color(color_val));
                continue;
            }

            // 3. 그 외의 단어는 사용자 정의 스타일(SpanAttr::Color(Named)) 혹은 일단 무시하거나 커스텀 색상으로 간주
            attrs.push(SpanAttr::Color(ColorVal::Named(part.to_string())));
        }

        if !attrs.is_empty() {
            self.position += consumed;
            return Some(Token::SpanOpen(attrs));
        }

        None
    }

    /// 색상 파라미터 파싱 유틸리티
    fn parse_color_attr(&self, s: &str) -> Option<ColorVal> {
        let upper = s.to_uppercase();

        // 1. C=값
        if let Some(_val) = upper.strip_prefix("C=") {
            let mut val_str = upper[2..].trim();
            if val_str.is_empty() {
                return Some(ColorVal::Named("".to_string()));
            }
            if val_str.starts_with('(') && val_str.ends_with(')') {
                val_str = val_str[1..val_str.len() - 1].trim();
            }
            let nums: Vec<&str> = val_str.split(|c: char| c == ',' || c.is_whitespace())
                .filter(|item| !item.is_empty())
                .collect();

            if nums.len() == 3 {
                let r = u8::from_str(nums[0]).unwrap_or(0);
                let g = u8::from_str(nums[1]).unwrap_or(0);
                let b = u8::from_str(nums[2]).unwrap_or(0);
                return Some(ColorVal::Rgb(r, g, b));
            } else if nums.len() == 4 {
                let c = u8::from_str(nums[0]).unwrap_or(0);
                let m = u8::from_str(nums[1]).unwrap_or(0);
                let y = u8::from_str(nums[2]).unwrap_or(0);
                let k = u8::from_str(nums[3]).unwrap_or(0);
                return Some(ColorVal::Cmyk(c, m, y, k));
            } else if nums.len() == 1 {
                let hex_val = nums[0];
                if hex_val.starts_with('#') {
                    return Some(ColorVal::Hex(hex_val.to_string()));
                } else if hex_val.chars().all(|c| c.is_ascii_hexdigit()) && (hex_val.len() == 3 || hex_val.len() == 6) {
                    return Some(ColorVal::Hex(format!("#{}", hex_val)));
                } else {
                    return Some(ColorVal::Named(hex_val.to_string()));
                }
            } else {
                return Some(ColorVal::Named(val_str.to_string()));
            }
        }

        // 2. RGB(값)
        if upper.starts_with("RGB(") && upper.ends_with(')') {
            let inner = &s[4..s.len() - 1].trim();
            let nums: Vec<&str> = inner.split(|c: char| c == ',' || c.is_whitespace())
                .filter(|item| !item.is_empty())
                .collect();
            if nums.len() == 3 {
                let r = u8::from_str(nums[0]).unwrap_or(0);
                let g = u8::from_str(nums[1]).unwrap_or(0);
                let b = u8::from_str(nums[2]).unwrap_or(0);
                return Some(ColorVal::Rgb(r, g, b));
            }
        }

        // 3. HEX(값)
        if upper.starts_with("HEX(") && upper.ends_with(')') {
            let inner = s[4..s.len() - 1].trim();
            if inner.starts_with('#') {
                return Some(ColorVal::Hex(inner.to_string()));
            } else {
                return Some(ColorVal::Hex(format!("#{}", inner)));
            }
        }

        // 4. C(값)
        if upper.starts_with("C(") && upper.ends_with(')') {
            let inner = &s[2..s.len() - 1].trim();
            if inner.is_empty() {
                return Some(ColorVal::Named("".to_string()));
            }
            let nums: Vec<&str> = inner.split(|c: char| c == ',' || c.is_whitespace())
                .filter(|item| !item.is_empty())
                .collect();

            if nums.len() == 1 {
                let hex_val = nums[0];
                if hex_val.starts_with('#') {
                    return Some(ColorVal::Hex(hex_val.to_string()));
                } else if hex_val.chars().all(|c| c.is_ascii_hexdigit()) && (hex_val.len() == 3 || hex_val.len() == 6) {
                    return Some(ColorVal::Hex(format!("#{}", hex_val)));
                } else {
                    return Some(ColorVal::Named(hex_val.to_string()));
                }
            } else if nums.len() == 3 {
                let r = u8::from_str(nums[0]).unwrap_or(0);
                let g = u8::from_str(nums[1]).unwrap_or(0);
                let b = u8::from_str(nums[2]).unwrap_or(0);
                return Some(ColorVal::Rgb(r, g, b));
            } else if nums.len() == 4 {
                let c = u8::from_str(nums[0]).unwrap_or(0);
                let m = u8::from_str(nums[1]).unwrap_or(0);
                let y = u8::from_str(nums[2]).unwrap_or(0);
                let k = u8::from_str(nums[3]).unwrap_or(0);
                return Some(ColorVal::Cmyk(c, m, y, k));
            }
        }

        None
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

        if upper == "TL" || upper == "TB" || upper == "TBL" || 
           upper.starts_with("TL(") || upper.starts_with("TB(") || upper.starts_with("TBL(") {
            let name = if inner.contains('(') {
                let start_idx = inner.find('(').unwrap();
                let mut end_idx = inner.len();
                if inner.ends_with(')') {
                    end_idx -= 1;
                }
                Some(inner[start_idx + 1..end_idx].trim().to_string())
            } else {
                None
            };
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
    fn test_lists_and_quotes() {
        let mut lexer = Lexer::new("> quote\n- list1\n* list2\n#. order1\n# order2");
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0], Token::BlockQuote);
        assert_eq!(tokens[1], Token::Text("quote".to_string()));
        assert_eq!(tokens[3], Token::UnorderedList);
        assert_eq!(tokens[4], Token::Text("list1".to_string()));
        assert_eq!(tokens[6], Token::UnorderedList);
        assert_eq!(tokens[7], Token::Text("list2".to_string()));
        assert_eq!(tokens[9], Token::OrderedList);
        assert_eq!(tokens[10], Token::Text("order1".to_string()));
        assert_eq!(tokens[12], Token::OrderedList);
        assert_eq!(tokens[13], Token::Text("order2".to_string()));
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
        
        // Named
        if let Token::SpanOpen(attrs) = &tokens[0] {
            assert_eq!(attrs[0], SpanAttr::Color(ColorVal::Named("RED".to_string())));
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
        assert_eq!(tokens[4], Token::Text("    [B] this is not bold".to_string()));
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
}

