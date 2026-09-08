//! Token 스트림을 AST(`Document`)로 변환하는 Parser 구현 (`pgml-arch-refactor-003`).
//!
//! 입력: `Lexer::tokenize()`가 생성한 `Vec<Token>`.
//! 출력: `crate::parser::ast::Document`.
//!
//! # 모듈 구조
//!
//! - [`mod@block`] — 블록 타입별 파싱 로직 (Heading, Paragraph, CodeBlock, Table, List, BlockQuote)
//! - [`mod@inline`] — 인라인 파싱 로직 + `ActiveAttrs` + `StopReason`

pub mod block;
pub mod inline;

use crate::error::ParseError;
use crate::ast::{Block, Document, SourceSpan};
use crate::lexer::Token;

/// Token 스트림 → `Document` 변환기.
pub struct Parser<'a> {
    tokens: Vec<Token<'a>>,
    pos: usize,
    line_no: u32,
    /// 본문 중 등장한 각주 내용들. 문서 마지막에 블록으로 이어붙인다.
    footnotes: Vec<Block>,
}

/// 편의 함수: 토큰 스트림을 바로 `Document`로 변환한다.
pub fn parse(tokens: Vec<Token<'_>>, title: impl Into<String>) -> Result<Document, ParseError> {
    Parser::new(tokens).parse_document(title)
}

impl<'a> Parser<'a> {
    pub fn new(tokens: Vec<Token<'a>>) -> Self {
        Self { tokens, pos: 0, line_no: 1, footnotes: Vec::new() }
    }

    /// 전체 토큰 스트림을 소비하여 `Document`를 만든다.
    pub fn parse_document(mut self, title: impl Into<String>) -> Result<Document, ParseError> {
        let mut blocks = Vec::new();
        while !self.at_end() {
            if let Some(block) = self.parse_block()? {
                blocks.push(block);
            }
        }
        blocks.append(&mut self.footnotes);
        Ok(Document::new(title.into()).with_blocks(blocks))
    }

    pub(crate) fn at_end(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    pub(crate) fn peek(&self) -> Option<&Token<'a>> {
        self.tokens.get(self.pos)
    }

    /// 현재 토큰을 소비하고 반환한다 (줄 번호도 함께 갱신).
    pub(crate) fn bump(&mut self) -> Option<Token<'a>> {
        let tok = self.peek().cloned();
        if let Some(ref t) = tok {
            if matches!(t, Token::Newline) {
                self.line_no += 1;
            }
            self.pos += 1;
        }
        tok
    }

    pub(crate) fn consume_optional_newline(&mut self) {
        if matches!(self.peek(), Some(Token::Newline)) {
            self.bump();
        }
    }

    pub(crate) fn peek_is_blank_line(&self) -> bool {
        matches!(self.peek(), Some(Token::Newline))
    }

    pub(crate) fn peek_starts_new_block(&self) -> bool {
        matches!(
            self.peek(),
            Some(Token::HeaderOpen(_))
                | Some(Token::HorizontalRule)
                | Some(Token::UnorderedList)
                | Some(Token::OrderedList)
                | Some(Token::BlockQuote)
                | Some(Token::CodeBlockOpen(_))
                | Some(Token::TableOpen(_))
        )
    }

    pub(crate) fn span_from(&self, start_line: u32) -> SourceSpan {
        SourceSpan { start_line, start_col: 0, end_line: self.line_no, end_col: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::BlockType;
    use crate::lexer::{Lexer, SpanAttr};

    fn parse_source(src: &str) -> Document {
        let tokens = Lexer::new(src).tokenize();
        parse(tokens, "Test").expect("parse should succeed")
    }

    fn try_parse_source(src: &str) -> Result<Document, ParseError> {
        let tokens = Lexer::new(src).tokenize();
        parse(tokens, "Test")
    }

    #[test]
    fn test_paragraph_merges_across_lines_until_blank_line() {
        let doc = parse_source("첫 번째 줄\n두 번째 줄\n\n새로운 단락");
        assert_eq!(doc.blocks.len(), 2);
        match &doc.blocks[0].kind {
            BlockType::Paragraph { inline } => {
                let joined: String = inline.iter().map(|s| s.text.as_str()).collect();
                assert_eq!(joined, "첫 번째 줄 두 번째 줄");
            }
            other => panic!("unexpected: {:?}", other),
        }
        match &doc.blocks[1].kind {
            BlockType::Paragraph { inline } => {
                assert_eq!(inline[0].text, "새로운 단락");
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_heading_levels() {
        let doc = parse_source("[H1] 최상위 헤더\n[H3] 세 번째 레벨 헤더");
        assert_eq!(doc.blocks.len(), 2);
        match &doc.blocks[0].kind {
            BlockType::Heading { level, inline } => {
                assert_eq!(*level, 1);
                assert_eq!(inline[0].text.trim(), "최상위 헤더");
            }
            other => panic!("unexpected: {:?}", other),
        }
        match &doc.blocks[1].kind {
            BlockType::Heading { level, .. } => assert_eq!(*level, 3),
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_horizontal_rule_aliases() {
        for tag in ["[HR]", "[HZ]", "[HRZ]"] {
            let doc = parse_source(tag);
            assert_eq!(doc.blocks.len(), 1, "tag={tag}");
            assert!(matches!(doc.blocks[0].kind, BlockType::HorizontalRule), "tag={tag}");
        }
    }

    #[test]
    fn test_unordered_list_merges_items() {
        let doc = parse_source("- 첫 번째 항목\n- 두 번째 항목");
        assert_eq!(doc.blocks.len(), 1);
        match &doc.blocks[0].kind {
            BlockType::List { ordered, items } => {
                assert!(!ordered);
                assert_eq!(items.len(), 2);
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_ordered_list_merges_items() {
        let doc = parse_source("#. 첫 번째 순서 항목\n#. 두 번째 순서 항목");
        match &doc.blocks[0].kind {
            BlockType::List { ordered, items } => {
                assert!(ordered);
                assert_eq!(items.len(), 2);
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_blockquote() {
        let doc = parse_source("> 이것은 인용구 내용입니다.");
        match &doc.blocks[0].kind {
            BlockType::BlockQuote { children } => {
                assert_eq!(children.len(), 1);
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_code_block_ignores_inline_tags() {
        let doc = parse_source("[CD]\n코드 내용 [B]1\n코드 내용 2\n[/CD]");
        match &doc.blocks[0].kind {
            BlockType::CodeBlock { code, .. } => {
                assert_eq!(code, "코드 내용 [B]1\n코드 내용 2");
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_unclosed_code_block_is_error() {
        let err = try_parse_source("[CD]\n코드 내용").unwrap_err();
        assert!(matches!(err, ParseError::UnclosedTag { .. }));
    }

    #[test]
    fn test_table_structure() {
        let doc = parse_source("[TL(테이블 이름)]\n데이터1\t데이터2\n데이터3\t데이터4\n[/TL]");
        match &doc.blocks[0].kind {
            BlockType::Table { name, rows } => {
                assert_eq!(name.as_deref(), Some("테이블 이름"));
                assert_eq!(rows.len(), 2);
                assert_eq!(rows[0].cells.len(), 2);
                assert_eq!(rows[0].cells[0].inline[0].text, "데이터1");
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_inline_style_combination_single_span() {
        let doc = parse_source("[B I UL]굵고 기울고 밑줄 친 텍스트[/TC]");
        match &doc.blocks[0].kind {
            BlockType::Paragraph { inline } => {
                assert_eq!(inline.len(), 1);
                assert_eq!(inline[0].attrs.len(), 3);
                assert!(inline[0].attrs.contains(&SpanAttr::Bold));
                assert!(inline[0].attrs.contains(&SpanAttr::Italic));
                assert!(inline[0].attrs.contains(&SpanAttr::Underline));
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_partial_close_removes_only_that_attribute() {
        let doc = parse_source("[B I CL]A[/B]B[/I]C[/CL]");
        match &doc.blocks[0].kind {
            BlockType::Paragraph { inline } => {
                assert_eq!(inline[0].text, "A");
                assert!(inline[0].attrs.contains(&SpanAttr::Bold));
                assert!(inline[0].attrs.contains(&SpanAttr::Italic));
                assert!(inline[0].attrs.contains(&SpanAttr::Strikethrough));

                assert_eq!(inline[1].text, "B");
                assert!(!inline[1].attrs.contains(&SpanAttr::Bold));
                assert!(inline[1].attrs.contains(&SpanAttr::Italic));
                assert!(inline[1].attrs.contains(&SpanAttr::Strikethrough));

                assert_eq!(inline[2].text, "C");
                assert!(!inline[2].attrs.contains(&SpanAttr::Italic));
                assert!(inline[2].attrs.contains(&SpanAttr::Strikethrough));
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_color_named_preset() {
        let doc = parse_source("[C=red]빨간색 텍스트[/TC]");
        match &doc.blocks[0].kind {
            BlockType::Paragraph { inline } => {
                assert!(inline[0].attrs.iter().any(|a| matches!(a, SpanAttr::Color(_))));
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_footnote_reference_and_content_split() {
        let doc = parse_source("본문 내용입니다.[fn]첫 번째 각주 내용입니다.[/fn]\n다른 내용입니다.");
        let paragraph_has_ref = doc.blocks.iter().any(|b| match &b.kind {
            BlockType::Paragraph { inline } => inline
                .iter()
                .any(|s| s.attrs.iter().any(|a| matches!(a, SpanAttr::FootnoteRef(1)))),
            _ => false,
        });
        assert!(paragraph_has_ref);

        let footnote_block = doc.blocks.iter().find(|b| matches!(b.kind, BlockType::Footnote { .. }));
        assert!(footnote_block.is_some());
        if let BlockType::Footnote { children, .. } = &footnote_block.unwrap().kind {
            match &children[0].kind {
                BlockType::Paragraph { inline } => {
                    assert_eq!(inline[0].text, "첫 번째 각주 내용입니다.");
                }
                other => panic!("unexpected: {:?}", other),
            }
        }
    }

    #[test]
    fn test_escape_backtick_produces_literal_text() {
        let doc = parse_source("`[B]이스케이프된 텍스트");
        match &doc.blocks[0].kind {
            BlockType::Paragraph { inline } => {
                let joined: String = inline.iter().map(|s| s.text.as_str()).collect();
                assert_eq!(joined, "[B]이스케이프된 텍스트");
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_orphan_close_tag_is_error() {
        let err = try_parse_source("[/TL]\n일반 텍스트").unwrap_err();
        assert!(matches!(err, ParseError::UnexpectedToken { .. }));
    }
}
