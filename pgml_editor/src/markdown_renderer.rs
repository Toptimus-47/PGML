//! AST → Markdown 렌더러 (`pgml-renderer-markdown-001`).
//!
//! [`crate::Renderer`] 트레이트를 구현하며, AST [`Document`](pgml::ast::Document)를
//! Markdown 문자열로 변환한다.
//!
//! 블록 매핑:
//! - Heading → `# ` text (레벨에 따라 # 개수 증가)
//! - Paragraph → text
//! - CodeBlock → ``` ``` (언어 지정 가능)
//! - BlockQuote → `> `
//! - List → `- ` (unordered) / `1. ` (ordered)
//! - Table → GFM pipe table
//! - HorizontalRule → `---`
//! - Footnote → `[^n]: …` (문서 순번 n — 본문 참조와 1:1)
//!
//! 인라인 매핑:
//! - Bold → `**text**`
//! - Italic → `*text*`
//! - Underline → `<u>text</u>` (HTML fallback)
//! - Strikethrough → `~~text~~`
//! - Color → `<span style="color: …">text</span>` (인라인 HTML)
//! - Highlight → `<mark>text</mark>` (인라인 HTML)
//!
//! 이스케이프(최소 규칙, ADR-S5 F3-2): `*` `_` `` ` `` `[` `]` `<` `>` 는 항상,
//! `#` 는 행두에서만, `|` 는 표 셀에서만 백슬래시로 이스케이프한다.

use pgml::Renderer;
use pgml::ast::{Block, BlockType, Document, InlineSpan};
use pgml::error::RenderError;
use pgml::lexer::SpanAttr;
use std::fmt::Write;

/// AST → Markdown 문자열 변환기.
///
/// Why: Color/Highlight 를 인라인 HTML 로 출력하므로 "미지원 속성" 플래그가 사라졌다 (ADR-S5 F3-3).
#[derive(Default, Debug, Clone, Copy)]
pub struct MarkdownRenderer;

impl Renderer for MarkdownRenderer {
    type Output = String;

    fn render(&self, doc: &Document) -> Result<Self::Output, RenderError> {
        let mut md = String::new();
        // Why: 각주 정의 라벨을 문서 순번(1..n)으로 부여해 본문 `[^n]` 참조와 1:1 로 맞춘다 (F3-1).
        let mut footnote_index: u32 = 0;
        for block in &doc.blocks {
            self.render_block_to_md(block, &mut md, &mut footnote_index)?;
        }
        Ok(md)
    }
}

impl MarkdownRenderer {
    fn render_block_to_md(
        &self,
        block: &Block,
        out: &mut String,
        footnote_index: &mut u32,
    ) -> Result<(), RenderError> {
        match &block.kind {
            BlockType::Heading { level, inline } => {
                let prefix = "#".repeat(*level as usize);
                writeln!(out, "{} {}", prefix, self.render_inline_to_md(inline)?).unwrap();
                writeln!(out).unwrap();
            }
            BlockType::Paragraph { inline } => {
                let text = self.render_inline_to_md(inline)?;
                if !text.is_empty() {
                    writeln!(out, "{}\n", text).unwrap();
                }
            }
            BlockType::CodeBlock { language, code } => {
                let lang = language.as_deref().unwrap_or("");
                writeln!(out, "```{}", lang).unwrap();
                write!(out, "{}", code).unwrap();
                if !code.ends_with('\n') {
                    writeln!(out).unwrap();
                }
                writeln!(out, "```\n").unwrap();
            }
            BlockType::BlockQuote { children } => {
                for child in children {
                    let mut child_md = String::new();
                    self.render_block_to_md(child, &mut child_md, footnote_index)?;
                    for line in child_md.lines() {
                        writeln!(out, "> {}", line).unwrap();
                    }
                }
                writeln!(out).unwrap();
            }
            BlockType::List { ordered, items } => {
                for (i, item) in items.iter().enumerate() {
                    let prefix = if *ordered {
                        format!("{}. ", i + 1)
                    } else {
                        "- ".to_string()
                    };
                    write!(out, "{}", prefix).unwrap();
                    for child in &item.children {
                        if let BlockType::Paragraph { inline } = &child.kind {
                            write!(out, "{}", self.render_inline_to_md(inline)?).unwrap();
                        }
                    }
                    writeln!(out).unwrap();
                }
                writeln!(out).unwrap();
            }
            BlockType::Table { name, rows } => {
                if let Some(title) = name
                    && !title.is_empty()
                {
                    writeln!(out, "<!-- {} -->", title).unwrap();
                }
                if rows.is_empty() {
                    return Ok(());
                }
                // GFM pipe table: 헤더 행 + 구분 행 + 데이터 행
                // 첫 행을 헤더로 간주
                // Why: 셀 안의 `|` 는 표 구조를 깨므로 셀 전용 이스케이프를 쓴다 (F3-2).
                let header_cells: Vec<String> = rows[0]
                    .cells
                    .iter()
                    .map(|c| self.render_inline_to_cell(&c.inline).unwrap_or_default())
                    .collect();
                writeln!(out, "| {} |", header_cells.join(" | ")).unwrap();
                writeln!(
                    out,
                    "|{}|",
                    header_cells
                        .iter()
                        .map(|_| " --- ")
                        .collect::<Vec<_>>()
                        .join("|")
                )
                .unwrap();

                for row in &rows[1..] {
                    let cells: Vec<String> = row
                        .cells
                        .iter()
                        .map(|c| self.render_inline_to_cell(&c.inline).unwrap_or_default())
                        .collect();
                    writeln!(out, "| {} |", cells.join(" | ")).unwrap();
                }
                writeln!(out).unwrap();
            }
            BlockType::HorizontalRule => {
                writeln!(out, "---\n").unwrap();
            }
            BlockType::Footnote { label: _, children } => {
                // Why: 정의 라벨을 본문 참조와 같은 문서 순번으로 통일한다 (F3-1).
                *footnote_index += 1;
                write!(out, "[^{}]: ", footnote_index).unwrap();
                for child in children {
                    if let BlockType::Paragraph { inline } = &child.kind {
                        write!(out, "{}", self.render_inline_to_md(inline)?).unwrap();
                    }
                }
                writeln!(out, "\n").unwrap();
            }
        }
        Ok(())
    }

    fn render_inline_to_md(&self, inline: &[InlineSpan]) -> Result<String, RenderError> {
        self.render_inline_ctx(inline, false)
    }

    /// 표 셀 전용 — 셀 안의 `|` 를 이스케이프해 GFM 파이프 표 구조를 보존한다 (F3-2).
    fn render_inline_to_cell(&self, inline: &[InlineSpan]) -> Result<String, RenderError> {
        self.render_inline_ctx(inline, true)
    }

    fn render_inline_ctx(
        &self,
        inline: &[InlineSpan],
        in_table: bool,
    ) -> Result<String, RenderError> {
        let mut out = String::new();
        for span in inline {
            // Why: 행두 `#` 만 헤더로 오인되므로 "라인 시작 여부"를 함께 판정한다 (F3-2).
            let escaped = escape_markdown(&span.text, out.is_empty(), in_table);
            if span.attrs.is_empty() {
                out.push_str(&escaped);
                continue;
            }

            // 단일 SpanAttr 기준으로 처리 (여러 attr이면 순차 적용)
            let mut pre = String::new();
            let mut post = String::new();

            for attr in &span.attrs {
                match attr {
                    SpanAttr::Bold => {
                        pre.push_str("**");
                        post.insert_str(0, "**");
                    }
                    SpanAttr::Italic => {
                        pre.push('*');
                        post.insert(0, '*');
                    }
                    SpanAttr::Underline => {
                        pre.push_str("<u>");
                        post.insert_str(0, "</u>");
                    }
                    SpanAttr::Strikethrough => {
                        pre.push_str("~~");
                        post.insert_str(0, "~~");
                    }
                    // Why: 존재하지 않는 Markdown 문법 대신 인라인 HTML 로 보존한다 (F3-3).
                    SpanAttr::Highlight => {
                        pre.push_str("<mark>");
                        post.insert_str(0, "</mark>");
                    }
                    SpanAttr::Color(v) => {
                        pre.push_str("<span style=\"color: ");
                        pre.push_str(&crate::html_renderer::color_val_to_css(v));
                        pre.push_str(";\">");
                        post.insert_str(0, "</span>");
                    }
                    SpanAttr::FootnoteRef(idx) => {
                        write!(out, "[^{}]", idx).unwrap();
                    }
                    SpanAttr::Link(_) | SpanAttr::Image { .. } => {}
                }
            }

            out.push_str(&pre);
            out.push_str(&escaped);
            out.push_str(&post);
        }
        Ok(out)
    }
}

/// Markdown 최소 이스케이프 규칙 (ADR-S5 F3-2).
///
/// `*` `_` `` ` `` `[` `]` `<` `>` 는 항상, `#` 는 행두에서만, `|` 는 표 셀에서만
/// 백슬래시를 붙인다. 과잉 이스케이프로 가독성을 해치지 않도록 목록을 최소로 고정한다(R5).
fn escape_markdown(text: &str, at_line_start: bool, in_table: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for (idx, c) in text.chars().enumerate() {
        let needs_escape = match c {
            '*' | '_' | '`' | '[' | ']' | '<' | '>' => true,
            '#' => at_line_start && idx == 0,
            '|' => in_table,
            _ => false,
        };
        if needs_escape {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use pgml::ast::{Block, Document, InlineSpan};
    use pgml::lexer::SpanAttr;

    fn make_doc(blocks: Vec<Block>) -> Document {
        Document::new("Test".to_string()).with_blocks(blocks)
    }

    fn make_inline(text: &str) -> Vec<InlineSpan> {
        vec![InlineSpan::new(text.to_string())]
    }

    fn render_md(doc: &Document) -> String {
        MarkdownRenderer
            .render(doc)
            .expect("MD render should succeed")
    }

    #[test]
    fn test_md_heading() {
        let doc = make_doc(vec![Block::new(BlockType::Heading {
            level: 1,
            inline: make_inline("Title"),
        })]);
        let md = render_md(&doc);
        assert!(md.starts_with("# Title"));
    }

    #[test]
    fn test_md_paragraph() {
        let doc = make_doc(vec![Block::new(BlockType::Paragraph {
            inline: make_inline("Hello"),
        })]);
        let md = render_md(&doc);
        assert!(md.contains("Hello"));
    }

    #[test]
    fn test_md_code_block() {
        let doc = make_doc(vec![Block::new(BlockType::CodeBlock {
            language: Some("rust".to_string()),
            code: "fn main() {}".to_string(),
        })]);
        let md = render_md(&doc);
        assert!(md.contains("```rust"));
        assert!(md.contains("fn main()"));
    }

    #[test]
    fn test_md_inline_bold_italic() {
        let inline = vec![
            InlineSpan::new("Bold").with_attrs(vec![SpanAttr::Bold]),
            InlineSpan::new(" and "),
            InlineSpan::new("Italic").with_attrs(vec![SpanAttr::Italic]),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let md = render_md(&doc);
        assert!(md.contains("**Bold**"));
        assert!(md.contains("*Italic*"));
    }

    #[test]
    fn test_md_strikethrough() {
        let inline = vec![InlineSpan::new("Struck").with_attrs(vec![SpanAttr::Strikethrough])];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let md = render_md(&doc);
        assert!(md.contains("~~Struck~~"));
    }

    #[test]
    fn test_md_color_renders_inline_html() {
        // Why: F3-3 — 미지원 주석을 제거하고 인라인 HTML 로 보존한다.
        let inline = vec![InlineSpan::new("Red").with_attrs(vec![SpanAttr::Color(
            pgml::lexer::ColorVal::Named("red".to_string()),
        )])];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let md = render_md(&doc);
        assert!(
            md.contains("<span style=\"color: red;\">Red</span>"),
            "Color 는 span style 로 출력되어야 한다: {md}"
        );
        assert!(
            !md.contains("<!-- unsupported"),
            "미지원 주석은 제거되어야 한다: {md}"
        );
    }

    #[test]
    fn test_md_highlight_renders_mark() {
        let inline = vec![InlineSpan::new("HL").with_attrs(vec![SpanAttr::Highlight])];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let md = render_md(&doc);
        assert!(
            md.contains("<mark>HL</mark>"),
            "Highlight 는 mark 로 출력: {md}"
        );
    }

    #[test]
    fn test_md_footnote_definition_matches_reference_label() {
        // Why: F3-1 — 정의 라벨과 본문 참조가 같은 순번(1..n)이어야 한다.
        let body = vec![
            InlineSpan::new("본문"),
            InlineSpan::new("각주").with_attrs(vec![SpanAttr::FootnoteRef(1)]),
        ];
        let doc = make_doc(vec![
            Block::new(BlockType::Paragraph { inline: body }),
            Block::new(BlockType::Footnote {
                label: Some("custom-label".to_string()),
                children: vec![Block::new(BlockType::Paragraph {
                    inline: make_inline("각주 내용"),
                })],
            }),
        ]);
        let md = render_md(&doc);
        assert!(md.contains("[^1]"), "본문 참조 라벨 누락: {md}");
        assert!(
            md.contains("[^1]: 각주 내용"),
            "정의 라벨이 순번으로 통일되어야 한다: {md}"
        );
        assert!(
            !md.contains("custom-label"),
            "원본 label 을 그대로 쓰면 참조와 불일치한다: {md}"
        );
    }

    #[test]
    fn test_md_table_pipe_in_cell_is_escaped() {
        let rows = vec![
            pgml::ast::TableRow::new(vec![
                pgml::ast::TableCell::new(make_inline("a|b")),
                pgml::ast::TableCell::new(make_inline("c")),
            ]),
            pgml::ast::TableRow::new(vec![
                pgml::ast::TableCell::new(make_inline("1")),
                pgml::ast::TableCell::new(make_inline("2")),
            ]),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Table { name: None, rows })]);
        let md = render_md(&doc);
        assert!(
            md.contains("a\\|b"),
            "표 셀 파이프는 이스케이프되어야 한다: {md}"
        );
    }

    #[test]
    fn test_md_inline_special_characters_are_escaped() {
        // Why: F3-2 최소 규칙 — `*` `_` `[` `]` `<` `>` 및 행두 `#`.
        let inline = vec![
            InlineSpan::new("*not bold* _x_ [y] <t>"),
            InlineSpan::new("# tail"),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let md = render_md(&doc);
        assert!(md.contains("\\*not bold\\*"), "`*` 이스케이프 누락: {md}");
        assert!(md.contains("\\_x\\_"), "`_` 이스케이프 누락: {md}");
        assert!(md.contains("\\[y\\]"), "`[]` 이스케이프 누락: {md}");
        assert!(md.contains("\\<t\\>"), "`<>` 이스케이프 누락: {md}");
    }

    #[test]
    fn test_md_leading_hash_is_escaped_only_at_line_start() {
        let doc = make_doc(vec![Block::new(BlockType::Paragraph {
            inline: vec![InlineSpan::new("#제목 아님")],
        })]);
        let md = render_md(&doc);
        assert!(md.contains("\\#제목 아님"), "행두 # 은 이스케이프: {md}");
    }

    #[test]
    fn test_md_horizontal_rule() {
        let doc = make_doc(vec![Block::new(BlockType::HorizontalRule)]);
        let md = render_md(&doc);
        assert!(md.contains("---"));
    }
}
