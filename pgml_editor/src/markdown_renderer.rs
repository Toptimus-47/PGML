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
//! - Footnote → `[^label]`
//!
//! 인라인 매핑:
//! - Bold → `**text**`
//! - Italic → `*text*`
//! - Underline → `<u>text</u>` (HTML fallback)
//! - Strikethrough → `~~text~~`
//! - Color → 보존 불가 (preserve_unsupported=false면 주석 처리)
//! - Highlight → 보존 불가 (preserve_unsupported=false면 주석 처리)

use pgml::error::RenderError;
use pgml::ast::{Block, BlockType, Document, InlineSpan};
use pgml::lexer::SpanAttr;
use pgml::Renderer;
use std::fmt::Write;

/// AST → Markdown 문자열 변환기.
///
/// # 플래그
/// - `preserve_unsupported`: true면 Color/Highlight를 HTML fallback으로 유지,
///   false면 `<!-- unsupported -->` 주석으로 대체한다.
#[derive(Default)]
pub struct MarkdownRenderer {
    pub preserve_unsupported: bool,
}


impl Renderer for MarkdownRenderer {
    type Output = String;

    fn render(&self, doc: &Document) -> Result<Self::Output, RenderError> {
        let mut md = String::new();
        let mut block_idx = 0usize;
        while block_idx < doc.blocks.len() {
            let block = &doc.blocks[block_idx];
            self.render_block_to_md(block, &mut md, &mut block_idx, &doc.blocks)?;
            block_idx += 1;
        }
        Ok(md)
    }
}

impl MarkdownRenderer {
    fn render_block_to_md(
        &self,
        block: &Block,
        out: &mut String,
        _idx: &mut usize,
        _all_blocks: &[Block],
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
                    self.render_block_to_md(child, &mut child_md, &mut 0, &[])?;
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
                    && !title.is_empty() {
                        writeln!(out, "<!-- {} -->", title).unwrap();
                    }
                if rows.is_empty() {
                    return Ok(());
                }
                // GFM pipe table: 헤더 행 + 구분 행 + 데이터 행
                // 첫 행을 헤더로 간주
                let header_cells: Vec<String> = rows[0]
                    .cells
                    .iter()
                    .map(|c| self.render_inline_to_md(&c.inline).unwrap_or_default())
                    .collect();
                writeln!(out, "| {} |", header_cells.join(" | ")).unwrap();
                writeln!(out, "|{}|", header_cells.iter().map(|_| " --- ").collect::<Vec<_>>().join("|")).unwrap();

                for row in &rows[1..] {
                    let cells: Vec<String> = row
                        .cells
                        .iter()
                        .map(|c| self.render_inline_to_md(&c.inline).unwrap_or_default())
                        .collect();
                    writeln!(out, "| {} |", cells.join(" | ")).unwrap();
                }
                writeln!(out).unwrap();
            }
            BlockType::HorizontalRule => {
                writeln!(out, "---\n").unwrap();
            }
            BlockType::Footnote { label, children } => {
                let label_text = label.as_deref().unwrap_or("note");
                write!(out, "[^{}]: ", label_text).unwrap();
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
        let mut out = String::new();
        for span in inline {
            let text = &span.text;
            if span.attrs.is_empty() {
                out.push_str(text);
                continue;
            }

            // 단일 SpanAttr 기준으로 처리 (여러 attr이면 순차 적용)
            let mut pre = String::new();
            let mut post = String::new();
            let mut has_unsupported = false;

            for attr in &span.attrs {
                match attr {
                    SpanAttr::Bold => { pre.push_str("**"); post.insert_str(0, "**"); }
                    SpanAttr::Italic => { pre.push('*'); post.insert(0, '*'); }
                    SpanAttr::Underline => {
                        pre.push_str("<u>");
                        post.insert_str(0, "</u>");
                    }
                    SpanAttr::Strikethrough => { pre.push_str("~~"); post.insert_str(0, "~~"); }
                    SpanAttr::Highlight => {
                        has_unsupported = true;
                    }
                    SpanAttr::Color(_) => {
                        has_unsupported = true;
                    }
                    SpanAttr::FootnoteRef(idx) => {
                        write!(out, "[^{}]", idx).unwrap();
                    }
                    SpanAttr::Link(_) | SpanAttr::Image { .. } => {}
                }
            }

            if has_unsupported && !self.preserve_unsupported {
                write!(out, "{}<!-- unsupported: {} -->{}", pre, text, post).unwrap();
            } else {
                write!(out, "{}{}{}", pre, text, post).unwrap();
            }
        }
        Ok(out)
    }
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
        let renderer = MarkdownRenderer::default();
        renderer.render(doc).expect("MD render should succeed")
    }

    #[test]
    fn test_md_heading() {
        let doc = make_doc(vec![
            Block::new(BlockType::Heading { level: 1, inline: make_inline("Title") }),
        ]);
        let md = render_md(&doc);
        assert!(md.starts_with("# Title"));
    }

    #[test]
    fn test_md_paragraph() {
        let doc = make_doc(vec![
            Block::new(BlockType::Paragraph { inline: make_inline("Hello") }),
        ]);
        let md = render_md(&doc);
        assert!(md.contains("Hello"));
    }

    #[test]
    fn test_md_code_block() {
        let doc = make_doc(vec![
            Block::new(BlockType::CodeBlock {
                language: Some("rust".to_string()),
                code: "fn main() {}".to_string(),
            }),
        ]);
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
        let inline = vec![
            InlineSpan::new("Struck").with_attrs(vec![SpanAttr::Strikethrough]),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let md = render_md(&doc);
        assert!(md.contains("~~Struck~~"));
    }

    #[test]
    fn test_md_color_unsupported() {
        let inline = vec![
            InlineSpan::new("Red").with_attrs(vec![SpanAttr::Color(
                pgml::lexer::ColorVal::Named("red".to_string()),
            )]),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let md = render_md(&doc);
        // 기본값 preserve_unsupported=false → 주석 처리
        assert!(md.contains("<!-- unsupported:"));
        assert!(md.contains("Red"));
    }

    #[test]
    fn test_md_horizontal_rule() {
        let doc = make_doc(vec![Block::new(BlockType::HorizontalRule)]);
        let md = render_md(&doc);
        assert!(md.contains("---"));
    }
}
