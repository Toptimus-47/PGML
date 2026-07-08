use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorVal {
    Named(String),
    Hex(String),
    Rgb(u8, u8, u8),
    Cmyk(u8, u8, u8, u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpanAttr {
    Bold,
    Italic,
    Underline,
    Strikethrough, // CL (가운뎃줄)
    Highlight,     // HL (강조)
    Color(ColorVal),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Token<'a> {
    HeaderOpen(u8),
    TableOpen,
    TableClose,
    TableBodyOpen,             // [TB]
    TableBodyClose,            // [/TB]
    FootnoteOpen(Option<&'a str>),
    FootnoteClose,
    HorizontalRule,
    SpanOpen(Vec<SpanAttr>),
    SpanClose(Option<String>), // None 이면 [/TC], Some(tag) 이면 [/B] 등 개별 닫기
    Text(String),              // 이스케이프가 반영된 텍스트
    Newline,
    Comment(&'a str),
    SoftLineBreak,
}

pub struct Lexer<'a> {
    input: &'a str,
    position: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Lexer { input, position: 0 }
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

        // 2. 가로줄 (Horizontal Rule): 단독 라인의 --- 또는 ***
        // 단, 현재 라인의 시작이거나 이전 문자가 개행인 경우에만 감지하도록 합니다.
        let is_line_start = self.position == 0 || self.input[..self.position].ends_with('\n');
        if is_line_start {
            if remaining.starts_with("---") {
                let count = remaining.chars().take_while(|&c| c == '-').count();
                let next_char = remaining.chars().nth(count);
                if next_char.is_none() || next_char == Some('\n') || next_char == Some('\r') {
                    self.position += count;
                    return Some(Token::HorizontalRule);
                }
            } else if remaining.starts_with("***") {
                let count = remaining.chars().take_while(|&c| c == '*').count();
                let next_char = remaining.chars().nth(count);
                if next_char.is_none() || next_char == Some('\n') || next_char == Some('\r') {
                    self.position += count;
                    return Some(Token::HorizontalRule);
                }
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
        if remaining.starts_with('[') {
            if let Some(close_idx) = remaining.find(']') {
                let inner = &remaining[1..close_idx];
                let token = self.parse_tag(inner, close_idx + 1);
                if let Some(tok) = token {
                    return Some(tok);
                }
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

    fn parse_tag(&mut self, inner: &'a str, consumed: usize) -> Option<Token<'a>> {
        let trimmed = inner.trim();
        let upper = trimmed.to_uppercase();

        // ── 닫는 태그 처리: [/TC] 또는 [/] 일괄 리셋 ─────────────────────────
        if upper == "/TC" || upper == "/" {
            self.position += consumed;
            return Some(Token::SpanClose(None));
        }

        // ── 블록 레벨 단독 태그 ──────────────────────────────────────────────
        match upper.as_str() {
            "TBL" => {
                self.position += consumed;
                return Some(Token::TableOpen);
            }
            "/TBL" => {
                self.position += consumed;
                return Some(Token::TableClose);
            }
            "TB" => {
                self.position += consumed;
                return Some(Token::TableBodyOpen);
            }
            "/TB" => {
                self.position += consumed;
                return Some(Token::TableBodyClose);
            }
            "FN" => {
                self.position += consumed;
                return Some(Token::FootnoteOpen(None));
            }
            "/FN" => {
                self.position += consumed;
                return Some(Token::FootnoteClose);
            }
            _ => {}
        }

        // 개별 속성 닫기 (예: [/B], [/적])
        if let Some(close_attr) = trimmed.strip_prefix('/') {
            let attr_upper = close_attr.trim().to_uppercase();
            let tag_name = match attr_upper.as_str() {
                "B" | "굵게" => "B".to_string(),
                "I" | "기울임" => "I".to_string(),
                "UL" | "밑줄" => "UL".to_string(),
                "CL" | "가운뎃줄" => "CL".to_string(),
                "HL" | "강조" => "HL".to_string(),
                _ => attr_upper,
            };
            self.position += consumed;
            return Some(Token::SpanClose(Some(tag_name)));
        }

        // ── 각주 파라미터 처리: [fn type(normal)] ────────────────────────────
        if upper.starts_with("FN ") {
            let param = &trimmed[3..].trim();
            self.position += consumed;
            return Some(Token::FootnoteOpen(Some(param)));
        }

        // ── 헤더 처리 (닫는 태그 없음, [H1] ~ [H6]) ───────────────────────────
        if upper.len() == 2 && upper.starts_with('H') {
            if let Some(digit_char) = upper.chars().nth(1) {
                if let Some(level) = digit_char.to_digit(10) {
                    if (1..=6).contains(&level) {
                        self.position += consumed;
                        return Some(Token::HeaderOpen(level as u8));
                    }
                }
            }
        }

        // ── 인라인 span (복합 속성) 파싱 ──────────────────────────────────────
        // 괄호 중첩을 고려하여 바깥쪽 공백/쉼표로 나누는 파서
        let mut parts = Vec::new();
        let mut start = 0;
        let mut in_parens = 0;
        let chars: Vec<char> = trimmed.chars().collect();
        for i in 0..chars.len() {
            let c = chars[i];
            if c == '(' {
                in_parens += 1;
            } else if c == ')' {
                if in_parens > 0 { in_parens -= 1; }
            } else if (c == ' ' || c == ',') && in_parens == 0 {
                let segment: String = chars[start..i].iter().collect();
                let seg_trimmed = segment.trim();
                if !seg_trimmed.is_empty() {
                    parts.push(seg_trimmed.to_string());
                }
                start = i + 1;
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
                "UL" | "밑줄" => {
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

        // 형식 1: C=값
        if let Some(val) = upper.strip_prefix("C=") {
            let val = val.trim();
            if val.starts_with('#') {
                return Some(ColorVal::Hex(val.to_string()));
            } else {
                return Some(ColorVal::Named(val.to_string()));
            }
        }

        // 형식 2: C(값)
        if upper.starts_with("C(") && upper.ends_with(')') {
            let inner = &s[2..s.len() - 1].trim();
            // 쉼표로 분할하여 RGB or CMYK 판별
            let nums: Vec<&str> = inner.split(',').map(|n| n.trim()).collect();

            if nums.len() == 1 {
                // HEX 단일 값일 수 있음 (예: C(F00))
                let hex_val = nums[0];
                if hex_val.starts_with('#') {
                    return Some(ColorVal::Hex(hex_val.to_string()));
                } else {
                    return Some(ColorVal::Hex(format!("#{}", hex_val)));
                }
            } else if nums.len() == 3 {
                // RGB
                let r = u8::from_str(nums[0]).unwrap_or(0);
                let g = u8::from_str(nums[1]).unwrap_or(0);
                let b = u8::from_str(nums[2]).unwrap_or(0);
                return Some(ColorVal::Rgb(r, g, b));
            } else if nums.len() == 4 {
                // CMYK
                let c = u8::from_str(nums[0]).unwrap_or(0);
                let m = u8::from_str(nums[1]).unwrap_or(0);
                let y = u8::from_str(nums[2]).unwrap_or(0);
                let k = u8::from_str(nums[3]).unwrap_or(0);
                return Some(ColorVal::Cmyk(c, m, y, k));
            }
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
        let mut lexer = Lexer::new("---\n***\nnot rule ---");
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0], Token::HorizontalRule);
        assert_eq!(tokens[2], Token::HorizontalRule);
        // "not rule ---"의 경우 라인의 시작이 아니거나 다른 텍스트가 있으므로 rule이 아님
        assert!(matches!(tokens.last().unwrap(), Token::Text(_)));
    }

    #[test]
    fn test_escape_character() {
        let mut lexer = Lexer::new("`[B] this is not bold");
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0], Token::Text("[B] this is not bold".to_string()));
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
        let mut lexer = Lexer::new("[C=red] [C(#FF0000)] [C(255,0,0)] [C(0,100,100,0)]");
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
    }
}
