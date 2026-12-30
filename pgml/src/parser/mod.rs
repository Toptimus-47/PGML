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

use crate::ast::{Block, Document, SourceSpan};
use crate::error::ParseError;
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
        Self {
            tokens,
            pos: 0,
            line_no: 1,
            footnotes: Vec::new(),
        }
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

    /// 연속된 주석 라인(과 그 뒤 개행)을 통째로 소비한다.
    ///
    /// Why: 주석은 AST 에 포함되지 않으므로(§3), 문단 이어붙임 여부를 판정하기 전에
    ///      미리 걷어내야 구분 공백이 주석 자리마다 누적되지 않는다 (L2-7).
    pub(crate) fn skip_comment_lines(&mut self) {
        while matches!(self.peek(), Some(Token::Comment(_))) {
            self.bump();
            self.consume_optional_newline();
        }
    }

    pub(crate) fn peek_is_blank_line(&self) -> bool {
        matches!(self.peek(), Some(Token::Newline))
    }

    pub(crate) fn peek_starts_new_block(&self) -> bool {
        // Why: 목록·인용 토큰은 깊이를 싣는 구조체 variant 다 — 깊이와 무관하게 "새 블록 시작"이다.
        matches!(
            self.peek(),
            Some(Token::HeaderOpen(_))
                | Some(Token::HorizontalRule)
                | Some(Token::UnorderedList { .. })
                | Some(Token::OrderedList { .. })
                | Some(Token::BlockQuote { .. })
                | Some(Token::CodeBlockOpen(_))
                | Some(Token::TableOpen(_))
        )
    }

    pub(crate) fn span_from(&self, start_line: u32) -> SourceSpan {
        SourceSpan {
            start_line,
            start_col: 0,
            end_line: self.line_no,
            end_col: 0,
        }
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
            assert!(
                matches!(doc.blocks[0].kind, BlockType::HorizontalRule),
                "tag={tag}"
            );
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
    fn test_table_empty_cell_positions_preserved() {
        // Why: `A\t\tC`는 3셀 행(가운데 빈 셀)이어야 한다. 빈 셀 위치가 보존되지 않으면
        //      사용자가 2번째 열을 편집해도 값이 3번째 열에 들어간다 (WS2-b, G3).
        let doc = parse_source("[TBL]\nA\t\tC\n[/TBL]");
        match &doc.blocks[0].kind {
            BlockType::Table { rows, .. } => {
                assert_eq!(rows[0].cells.len(), 3);
                assert_eq!(rows[0].cells[0].inline[0].text, "A");
                assert!(
                    rows[0].cells[1].inline.is_empty(),
                    "middle cell must be empty"
                );
                assert_eq!(rows[0].cells[2].inline[0].text, "C");
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_table_leading_and_trailing_empty_cells() {
        // `\tB\t` → [빈칸, B, 빈칸] 3셀.
        let doc = parse_source("[TBL]\n\tB\t\n[/TBL]");
        match &doc.blocks[0].kind {
            BlockType::Table { rows, .. } => {
                assert_eq!(rows[0].cells.len(), 3);
                assert!(rows[0].cells[0].inline.is_empty());
                assert_eq!(rows[0].cells[1].inline[0].text, "B");
                assert!(rows[0].cells[2].inline.is_empty());
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_table_short_row_padded_only_at_end() {
        // `A\t\tC`(3셀)과 `A\tB`(2셀) 혼합 시, 짧은 행은 말미에만 패딩된다.
        let doc = parse_source("[TBL]\nA\t\tC\nA\tB\n[/TBL]");
        match &doc.blocks[0].kind {
            BlockType::Table { rows, .. } => {
                assert_eq!(rows[0].cells.len(), 3);
                assert_eq!(rows[1].cells.len(), 3);
                // 두 번째 행: [A, B, 빈칸] — 패딩은 끝에만.
                assert_eq!(rows[1].cells[0].inline[0].text, "A");
                assert_eq!(rows[1].cells[1].inline[0].text, "B");
                assert!(rows[1].cells[2].inline.is_empty());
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
                assert!(
                    inline[0]
                        .attrs
                        .iter()
                        .any(|a| matches!(a, SpanAttr::Color(_)))
                );
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_footnote_reference_and_content_split() {
        let doc =
            parse_source("본문 내용입니다.[fn]첫 번째 각주 내용입니다.[/fn]\n다른 내용입니다.");
        let paragraph_has_ref = doc.blocks.iter().any(|b| match &b.kind {
            BlockType::Paragraph { inline } => inline.iter().any(|s| {
                s.attrs
                    .iter()
                    .any(|a| matches!(a, SpanAttr::FootnoteRef(1)))
            }),
            _ => false,
        });
        assert!(paragraph_has_ref);

        let footnote_block = doc
            .blocks
            .iter()
            .find(|b| matches!(b.kind, BlockType::Footnote { .. }));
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

    #[test]
    fn test_invalid_header_level_is_error() {
        // [H0]/[H7]~[H9]은 명세(1~6) 밖 → 유령이던 InvalidHeaderLevel을 실검증으로 승격.
        let err = try_parse_source("[H7] 잘못된 헤더 레벨").unwrap_err();
        assert!(
            matches!(err, ParseError::InvalidHeaderLevel { level: 7, .. }),
            "got: {err:?}"
        );

        let err0 = try_parse_source("[H0] 0레벨").unwrap_err();
        assert!(
            matches!(err0, ParseError::InvalidHeaderLevel { level: 0, .. }),
            "got: {err0:?}"
        );
    }

    #[test]
    fn test_invalid_color_value_is_error() {
        // HEX 값에 16진수 아닌 문자 → 유령이던 InvalidColorValue를 실검증으로 승격.
        let err = try_parse_source("[C=#ZZZZZZ]텍스트[/TC]").unwrap_err();
        assert!(
            matches!(err, ParseError::InvalidColorValue { .. }),
            "got: {err:?}"
        );

        // u8 범위(0~255) 초과 RGB 컴포넌트.
        let err2 = try_parse_source("[RGB(300,0,0)]텍스트[/TC]").unwrap_err();
        assert!(
            matches!(err2, ParseError::InvalidColorValue { .. }),
            "got: {err2:?}"
        );
    }

    #[test]
    fn test_mismatched_close_tag_is_error() {
        // 열지 않은 [B]를 닫으려는 경우 → 유령이던 MismatchedCloseTag를 실검증으로 승격.
        let err = try_parse_source("[I]기울임[/B]").unwrap_err();
        assert!(
            matches!(err, ParseError::MismatchedCloseTag { ref found, .. } if found == "B"),
            "got: {err:?}"
        );
    }

    #[test]
    fn test_matching_close_tags_are_accepted() {
        // 정상 매칭은 여전히 통과해야 한다(회귀 방지).
        assert!(try_parse_source("[B]굵게[/B]").is_ok());
        assert!(try_parse_source("[B I CL]A[/B]B[/I]C[/CL]").is_ok());
        assert!(try_parse_source("[굵게]텍스트[/굵게]").is_ok());
    }

    #[test]
    fn l2_6_indented_heading_has_no_ghost_paragraph() {
        // Why: §1.1 은 선행 공백을 허용하지만 빈 단락 생성은 어디에도 규정하지 않는다.
        //      종전에는 줄 선두 여백이 SoftLineBreak 토큰이 되어 빈 Paragraph 가 AST 에 끼어들었다.
        let doc = parse_source("   [H3] 들여쓴 헤더");
        assert_eq!(doc.blocks.len(), 1, "유령 블록이 없어야 한다");
        assert!(matches!(
            doc.blocks[0].kind,
            BlockType::Heading { level: 3, .. }
        ));
    }

    #[test]
    fn l2_7_comment_line_leaves_no_space_span() {
        // Why: §3 — 주석 라인은 문서 구조(AST)에 포함되지 않는다.
        //      종전에는 문단 이어붙임 구분 공백이 주석 자리마다 span 으로 남아 2개가 누적됐다.
        let doc = parse_source("https://example.org/a // 보존\n// 진짜 주석\n본문");
        match &doc.blocks[0].kind {
            BlockType::Paragraph { inline } => {
                let texts: Vec<&str> = inline.iter().map(|s| s.text.as_str()).collect();
                assert_eq!(texts, vec!["https://example.org/a // 보존", " ", "본문"]);
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    // ─── Sprint 6: 중첩 목록·인용 (ADR-S6 §2.1, LANGUAGE_SPEC §1.5) ───────────

    fn list_items(block: &crate::ast::Block) -> &[crate::ast::ListItem] {
        match &block.kind {
            BlockType::List { items, .. } => items,
            other => panic!("expected List, got {:?}", other),
        }
    }

    /// 목록/인용 중첩의 최대 블록 깊이를 센다 (평탄화 결과 검증용).
    fn max_nest_depth(block: &crate::ast::Block) -> usize {
        match &block.kind {
            BlockType::List { items, .. } => {
                1 + items
                    .iter()
                    .flat_map(|it| it.children.iter().skip(1))
                    .map(max_nest_depth)
                    .max()
                    .unwrap_or(0)
            }
            BlockType::BlockQuote { children } => {
                1 + children.iter().map(max_nest_depth).max().unwrap_or(0)
            }
            _ => 0,
        }
    }

    #[test]
    fn s6_nested_unordered_list_becomes_child_block() {
        // Why: §1.5.3 — 깊이 증가 = 자식, 같은 깊이 = 형제. 자식은 본문(children[0]) 뒤에 붙는다.
        let doc = parse_source("- a\n\t- a1\n\t- a2\n- b");
        assert_eq!(doc.blocks.len(), 1, "중첩은 최상위 블록을 늘리지 않는다");

        let items = list_items(&doc.blocks[0]);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].children.len(), 2, "본문 + 중첩 목록");
        assert!(matches!(
            items[0].children[0].kind,
            BlockType::Paragraph { .. }
        ));
        let nested = list_items(&items[0].children[1]);
        assert_eq!(nested.len(), 2);
        assert_eq!(items[1].children.len(), 1, "형제 항목에는 자식이 없다");
    }

    #[test]
    fn s6_nested_quote_becomes_child_block() {
        let doc = parse_source("> a\n\t> b");
        assert_eq!(doc.blocks.len(), 1);
        match &doc.blocks[0].kind {
            BlockType::BlockQuote { children } => {
                assert_eq!(children.len(), 2);
                assert!(matches!(children[0].kind, BlockType::Paragraph { .. }));
                assert!(matches!(children[1].kind, BlockType::BlockQuote { .. }));
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn s6_deeper_marker_of_other_kind_becomes_child_list() {
        // Why: §1.5.4 — 더 깊은 위치에서 종류가 바뀌면 부모 항목의 자식 목록(깊이 보존).
        let doc = parse_source("- a\n\t#. one\n\t#. two");
        assert_eq!(doc.blocks.len(), 1);
        let items = list_items(&doc.blocks[0]);
        match &items[0].children[1].kind {
            BlockType::List { ordered, items } => {
                assert!(*ordered, "자식 목록은 순서 목록이다");
                assert_eq!(items.len(), 2);
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn s6_same_indent_other_kind_starts_new_block() {
        // Why: §1.5.4 — 같은 깊이 혼합은 종전대로 새 목록 블록으로 분리한다.
        let doc = parse_source("- a\n#. b");
        assert_eq!(doc.blocks.len(), 2);
        assert!(matches!(
            doc.blocks[0].kind,
            BlockType::List { ordered: false, .. }
        ));
        assert!(matches!(
            doc.blocks[1].kind,
            BlockType::List { ordered: true, .. }
        ));
    }

    #[test]
    fn s6_dedent_returns_to_ancestor_level() {
        let doc = parse_source("- a\n\t- a1\n\t\t- a1x\n- b");
        assert_eq!(doc.blocks.len(), 1);
        let items = list_items(&doc.blocks[0]);
        assert_eq!(items.len(), 2, "깊이 감소 후 최상위 항목이 이어져야 한다");

        let level1 = list_items(&items[0].children[1]);
        assert_eq!(level1.len(), 1);
        assert_eq!(level1[0].children.len(), 2, "본문 + 2단계 자식");
    }

    #[test]
    fn s6_depth_is_clamped_not_failed() {
        // Why: §1.5.5 — 12단계 입력은 indent 8 에서 평탄화되고 파싱은 성공해야 한다.
        let src = "- L0\n\t- L1\n\t\t- L2\n\t\t\t- L3\n\t\t\t\t- L4\n\t\t\t\t\t- L5\n\t\t\t\t\t\t- L6\n\t\t\t\t\t\t\t- L7\n\t\t\t\t\t\t\t\t- L8\n\t\t\t\t\t\t\t\t\t- L9\n\t\t\t\t\t\t\t\t\t\t- L10\n\t\t\t\t\t\t\t\t\t\t\t- L11";
        let doc = try_parse_source(src).expect("깊이 초과는 오류가 아니다");
        // indent 상한 8 → 블록 깊이는 9단계(0~8)에서 멈춘다.
        assert_eq!(
            max_nest_depth(&doc.blocks[0]),
            crate::lexer::MAX_NEST_DEPTH as usize + 1,
            "상한 초과분은 같은 깊이로 평탄화된다"
        );
    }

    #[test]
    fn s6_flat_document_keeps_paragraph_only_children() {
        // Why: 계약 §2.1-4 — 들여쓰기 0 문서는 자식 블록이 생기지 않아야 한다(회귀 0).
        let doc = parse_source("- a\n- b\n> q1\n> q2");
        assert_eq!(doc.blocks.len(), 2);

        for item in list_items(&doc.blocks[0]) {
            assert_eq!(item.children.len(), 1, "평탄 문서 항목은 본문 1개만 가진다");
            assert!(matches!(item.children[0].kind, BlockType::Paragraph { .. }));
        }
        match &doc.blocks[1].kind {
            BlockType::BlockQuote { children } => {
                assert_eq!(children.len(), 2);
                assert!(
                    children
                        .iter()
                        .all(|c| matches!(c.kind, BlockType::Paragraph { .. }))
                );
            }
            other => panic!("unexpected: {:?}", other),
        }
    }
}
