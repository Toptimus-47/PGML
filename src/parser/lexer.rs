// --- Token 정의 (Zero-Copy) ---
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Token<'a> {
    // Block-level
    SectionOpen,           // [SECTION]
    SectionClose,          // [/SECTION]
    ContentOpen,           // [CONTENT]
    ContentClose,          // [/CONTENT]
    TitleOpen,             // [TITLE]
    TitleClose,            // [/TITLE]
    HeaderOpen(u8),        // [H1], [H2] -> 1, 2
    HeaderClose(u8),       // [/H1], [/H2]
    QuoteOpen,             // [QUOTE]
    QuoteClose,            // [/QUOTE]
    ListOpen,              // [LIST]
    ListClose,             // [/LIST]
    ListItem,              // '* ' 행
    TableOpen,             // [TBL]
    TableClose,            // [/TBL]
    CodeOpen(&'a str),     // [CD rust] -> lang = "rust"
    CodeClose,             // [/CD]

    // Inline style
    Bold,                  // [B]
    BoldClose,             // [/B]
    Italic,                // [I]
    ItalicClose,           // [/I]
    Underline,             // [U]
    UnderlineClose,        // [/U]
    SpanStyle(&'a str),    // [적] 등 커스텀 스타일
    SpanStyleClose(&'a str),
    StyleReset,            // [/] — 모든 인라인 스타일 초기화

    // Maintain
    MaintainOpen(&'a str), // [M 굵게] -> desc = "굵게"
    MaintainClose,         // [/M]

    // Primitives
    Text(&'a str),
    Comment(&'a str),      // // ...
    Newline,
    SoftLineBreak,         // 연속 3개 이상의 스페이스
}

// --- 렉서 ---
pub struct Lexer<'a> {
    input: &'a str,
    position: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Lexer { input, position: 0 }
    }

    /// 입력 전체를 렉싱하여 토큰 벡터로 반환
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

        // 개행
        if remaining.starts_with('\n') {
            self.position += 1;
            return Some(Token::Newline);
        }

        // 주석: // 로 시작하는 라인
        if remaining.starts_with("//") {
            let end = remaining.find('\n').unwrap_or(remaining.len());
            let comment = &remaining[2..end].trim();
            self.position += end;
            return Some(Token::Comment(comment));
        }

        // 소프트 줄바꿈: 스페이스 3개 이상
        if remaining.starts_with("   ") {
            let n = remaining.bytes().take_while(|&b| b == b' ').count();
            self.position += n;
            return Some(Token::SoftLineBreak);
        }

        // 목록 항목: '* ' 로 시작
        if remaining.starts_with("* ") {
            self.position += 2;
            return Some(Token::ListItem);
        }

        // 태그 파싱
        if remaining.starts_with('[') {
            if let Some(close) = remaining.find(']') {
                let tag = &remaining[1..close];
                let token = self.parse_tag(tag, close + 1);
                if let Some(tok) = token {
                    return Some(tok);
                }
            }
        }

        // 일반 텍스트: 다음 특수 문자까지
        let mut end = remaining.len();
        for (i, c) in remaining.char_indices() {
            if c == '[' || c == '\n' || (c == '/' && remaining[i..].starts_with("//")) {
                end = i;
                break;
            }
            // '* ' 목록 항목 감지
            if c == '*' && remaining[i..].starts_with("* ") {
                end = i;
                break;
            }
        }

        if end == 0 {
            // 단일 UTF-8 char 소비 (무한루프 방지)
            end = remaining
                .char_indices()
                .nth(1)
                .map(|(i, _)| i)
                .unwrap_or(remaining.len());
        }

        let text = &remaining[..end];
        self.position += end;
        Some(Token::Text(text))
    }

    fn parse_tag(&mut self, tag: &'a str, consumed: usize) -> Option<Token<'a>> {
        let tok = match tag {
            "SECTION"   => Some(Token::SectionOpen),
            "/SECTION"  => Some(Token::SectionClose),
            "CONTENT"   => Some(Token::ContentOpen),
            "/CONTENT"  => Some(Token::ContentClose),
            "TITLE"     => Some(Token::TitleOpen),
            "/TITLE"    => Some(Token::TitleClose),
            "H1"        => Some(Token::HeaderOpen(1)),
            "/H1"       => Some(Token::HeaderClose(1)),
            "H2"        => Some(Token::HeaderOpen(2)),
            "/H2"       => Some(Token::HeaderClose(2)),
            "H3"        => Some(Token::HeaderOpen(3)),
            "/H3"       => Some(Token::HeaderClose(3)),
            "QUOTE"     => Some(Token::QuoteOpen),
            "/QUOTE"    => Some(Token::QuoteClose),
            "LIST"      => Some(Token::ListOpen),
            "/LIST"     => Some(Token::ListClose),
            "TBL"       => Some(Token::TableOpen),
            "/TBL"      => Some(Token::TableClose),
            "/CD"       => Some(Token::CodeClose),
            "B"         => Some(Token::Bold),
            "/B"        => Some(Token::BoldClose),
            "I"         => Some(Token::Italic),
            "/I"        => Some(Token::ItalicClose),
            "U"         => Some(Token::Underline),
            "/U"        => Some(Token::UnderlineClose),
            "/"         => Some(Token::StyleReset),
            "/M"        => Some(Token::MaintainClose),
            _ => {
                // [CD lang] 패턴
                if let Some(lang) = tag.strip_prefix("CD ") {
                    Some(Token::CodeOpen(lang))
                }
                // [M desc] 패턴
                else if let Some(desc) = tag.strip_prefix("M ") {
                    Some(Token::MaintainOpen(desc))
                }
                // 그 외는 커스텀 스팬 스타일
                else if let Some(inner) = tag.strip_prefix('/') {
                    Some(Token::SpanStyleClose(inner))
                } else {
                    Some(Token::SpanStyle(tag))
                }
            }
        };
        if tok.is_some() {
            self.position += consumed;
        }
        tok
    }
}

// --- 단위 테스트 ---
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_tokens() {
        let input = "[SECTION]\n[TITLE]Hello[/TITLE]\n[/SECTION]";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize();
        assert!(tokens.contains(&Token::SectionOpen));
        assert!(tokens.contains(&Token::TitleOpen));
        assert!(tokens.contains(&Token::TitleClose));
        assert!(tokens.contains(&Token::SectionClose));
    }

    #[test]
    fn test_inline_bold() {
        let input = "Hello [B]World[/B]";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize();
        assert!(tokens.contains(&Token::Bold));
        assert!(tokens.contains(&Token::BoldClose));
    }

    #[test]
    fn test_code_open() {
        let input = "[CD rust]\nfn main() {}\n[/CD]";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize();
        assert!(tokens.contains(&Token::CodeOpen("rust")));
        assert!(tokens.contains(&Token::CodeClose));
    }

    #[test]
    fn test_comment() {
        let input = "// This is a comment\n[CONTENT]";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize();
        assert!(matches!(tokens[0], Token::Comment(_)));
    }

    #[test]
    fn test_list_items() {
        let input = "[LIST]\n* Organic Flow\n* Soft Shadows\n[/LIST]";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize();
        assert!(tokens.contains(&Token::ListOpen));
        assert!(tokens.contains(&Token::ListItem));
        assert!(tokens.contains(&Token::ListClose));
    }

    #[test]
    fn test_style_reset() {
        let input = "[B]bold[/]normal";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize();
        assert!(tokens.contains(&Token::StyleReset));
    }
}
