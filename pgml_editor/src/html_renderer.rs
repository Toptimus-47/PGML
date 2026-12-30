//! AST → HTML 렌더러 (`pgml-renderer-html-001`).
//!
//! [`crate::Renderer`] 트레이트를 구현하며, AST [`Document`](pgml::ast::Document)를
//! HTML 문자열로 변환한다.
//!
//! 블록 매핑:
//! - Heading → `<h1>`~`<h6>`
//! - Paragraph → `<p>`
//! - CodeBlock → `<pre><code>`
//! - BlockQuote → `<blockquote>`
//! - List → `<ul>`/`<ol>` + `<li>`
//! - Table → `<table>` + `<tr>`/`<td>`
//! - HorizontalRule → `<hr>`
//! - Footnote → `<div class="footnote">`
//!
//! 인라인 매핑:
//! - Bold → `<strong>`, Italic → `<em>`, Underline → `<u>`
//! - Strikethrough → `<s>`, Color → `<span style="color:...">`
//! - Highlight → `<mark>`, FootnoteRef → `<sup>`

use pgml::Renderer;
use pgml::ast::{Block, BlockType, Document, InlineSpan};
use pgml::error::RenderError;
use pgml::lexer::{ColorVal, SpanAttr};
use pgml::renderer::{cmyk_to_rgb, escape_html, is_valid_html_color};
use std::fmt::Write;

/// AST → HTML 문자열 변환기.
pub struct HtmlRenderer;

impl Renderer for HtmlRenderer {
    type Output = String;

    fn render(&self, doc: &Document) -> Result<Self::Output, RenderError> {
        let mut html = String::new();
        html.push_str("<!DOCTYPE html>\n<html>\n<head>\n");
        html.push_str(&format!(
            "<meta charset=\"utf-8\">\n<title>{}</title>\n",
            escape_html(&doc.metadata.title, false)
        ));
        html.push_str("<style>\n");
        html.push_str("body { font-family: sans-serif; max-width: 800px; margin: 0 auto; padding: 2em; line-height: 1.6; }\n");
        html.push_str(
            "pre { background: #f4f4f4; padding: 1em; border-radius: 4px; overflow-x: auto; }\n",
        );
        html.push_str("code { font-family: monospace; }\n");
        html.push_str("blockquote { border-left: 4px solid #ddd; margin: 1em 0; padding-left: 1em; color: #666; }\n");
        html.push_str("table { border-collapse: collapse; width: 100%; margin: 1em 0; }\n");
        html.push_str("th, td { border: 1px solid #ddd; padding: 8px; text-align: left; }\n");
        html.push_str("hr { border: none; border-top: 2px solid #ddd; margin: 2em 0; }\n");
        html.push_str(".footnote { font-size: 0.9em; color: #666; margin-top: 2em; padding-top: 1em; border-top: 1px solid #ddd; }\n");
        html.push_str("mark { background: #ffeb3b; padding: 0 2px; }\n");
        html.push_str("</style>\n</head>\n<body>\n");

        let mut footnote_counter: u32 = 0;
        for block in &doc.blocks {
            render_block_to_html(block, &mut html, &mut footnote_counter)?;
        }

        html.push_str("\n</body>\n</html>\n");
        Ok(html)
    }
}

fn render_block_to_html(
    block: &Block,
    out: &mut String,
    footnote_counter: &mut u32,
) -> Result<(), RenderError> {
    match &block.kind {
        BlockType::Heading { level, inline } => {
            let tag = level.min(&6);
            write!(out, "<h{}>", tag).unwrap();
            render_inline_to_html(inline, out)?;
            writeln!(out, "</h{}>", tag).unwrap();
        }
        BlockType::Paragraph { inline } => {
            out.push_str("<p>");
            render_inline_to_html(inline, out)?;
            out.push_str("</p>\n");
        }
        BlockType::CodeBlock { language, code } => {
            let lang_class = language
                .as_ref()
                .filter(|l| !l.is_empty())
                .map(|l| format!(" class=\"language-{}\"", escape_html(l, false)))
                .unwrap_or_default();
            out.push_str(&format!("<pre><code{}>", lang_class));
            out.push_str(&escape_html(code, true));
            out.push_str("</code></pre>\n");
        }
        BlockType::BlockQuote { children } => {
            out.push_str("<blockquote>\n");
            for child in children {
                render_block_to_html(child, out, footnote_counter)?;
            }
            out.push_str("</blockquote>\n");
        }
        BlockType::List { ordered, items } => {
            let tag = if *ordered { "ol" } else { "ul" };
            writeln!(out, "<{}>", tag).unwrap();
            for item in items {
                out.push_str("<li>");
                for child in &item.children {
                    render_block_to_html(child, out, footnote_counter)?;
                }
                out.push_str("</li>\n");
            }
            writeln!(out, "</{}>", tag).unwrap();
        }
        BlockType::Table { name, rows } => {
            out.push_str("<table>\n");
            // Why: <caption>은 <table>의 첫 자식이어야 W3C 표준상 유효 (Sprint 1 T5)
            if let Some(title) = name
                && !title.is_empty()
            {
                writeln!(out, "<caption>{}</caption>", escape_html(title, false)).unwrap();
            }
            for row in rows {
                out.push_str("<tr>");
                for cell in &row.cells {
                    out.push_str("<td>");
                    render_inline_to_html(&cell.inline, out)?;
                    out.push_str("</td>");
                }
                out.push_str("</tr>\n");
            }
            out.push_str("</table>\n");
        }
        BlockType::HorizontalRule => {
            out.push_str("<hr>\n");
        }
        BlockType::Footnote { label, children } => {
            // Why: 본문 참조 `href="#fnN"`와 매칭되는 앵커 id를 문서 순서(1-based)로 부여 (Sprint 1 T6)
            *footnote_counter += 1;
            let ordinal = *footnote_counter;
            let label_text = label
                .as_ref()
                .map(|l| format!("[{}]", escape_html(l, false)))
                .unwrap_or_default();
            write!(out, "<div class=\"footnote\" id=\"fn{}\">", ordinal).unwrap();
            if !label_text.is_empty() {
                write!(out, "<strong>{}</strong> ", label_text).unwrap();
            }
            for child in children {
                render_block_to_html(child, out, footnote_counter)?;
            }
            out.push_str("</div>\n");
        }
    }
    Ok(())
}

fn render_inline_to_html(inline: &[InlineSpan], out: &mut String) -> Result<(), RenderError> {
    for span in inline {
        let text = escape_html(&span.text, false);
        if span.attrs.is_empty() {
            out.push_str(&text);
            continue;
        }

        // 속성을 계층적으로 적용
        let mut pre = String::new();
        let mut post = String::new();

        for attr in &span.attrs {
            match attr {
                SpanAttr::Bold => {
                    pre.push_str("<strong>");
                    post.insert_str(0, "</strong>");
                }
                SpanAttr::Italic => {
                    pre.push_str("<em>");
                    post.insert_str(0, "</em>");
                }
                SpanAttr::Underline => {
                    pre.push_str("<u>");
                    post.insert_str(0, "</u>");
                }
                SpanAttr::Strikethrough => {
                    pre.push_str("<s>");
                    post.insert_str(0, "</s>");
                }
                SpanAttr::Highlight => {
                    pre.push_str("<mark>");
                    post.insert_str(0, "</mark>");
                }
                SpanAttr::Color(cv) => {
                    let css_color = color_val_to_css(cv);
                    if is_valid_html_color(&css_color) {
                        pre.push_str(&format!("<span style=\"color:{}\">", css_color));
                        post.insert_str(0, "</span>");
                    }
                }
                SpanAttr::FootnoteRef(idx) => {
                    pre.push_str(&format!("<sup><a href=\"#fn{}\">[{}]</a></sup>", idx, idx));
                }
                SpanAttr::Link(_) | SpanAttr::Image { .. } => {
                    // 링크/이미지는 SpanAttr로만 존재하며 AST에는 아직 미사용
                }
            }
        }

        out.push_str(&pre);
        out.push_str(&text);
        out.push_str(&post);
    }
    Ok(())
}

/// `ColorVal` → CSS 색상 문자열. Markdown 인라인 HTML 출력과 공유한다 (ADR-S5 F3-3).
///
/// Why `Hex` 에 `#` 를 다시 붙이지 않는가: `ColorVal::Hex` 는 접두 `#` 를 이미 포함한다(§2.6).
///      `##087F68` 이 되면 [`is_valid_html_color`] 가 거짓을 돌려줘 색 스팬이 통째로 사라진다.
/// Why CMYK 를 `rgb()` 로 바꾸는가: CSS 에 `cmyk()` 함수가 없어 그대로 넘기면 유효성 검사에서
///      탈락한다(§2.6 은 CMYK 를 1급 문법으로 규정). 변환식은 `pgml::span::cmyk_to_rgb` 단일 출처.
pub(crate) fn color_val_to_css(cv: &ColorVal) -> String {
    match cv {
        ColorVal::Named(name) => name.clone(),
        ColorVal::Hex(hex) => hex.clone(),
        ColorVal::Rgb(r, g, b) => format!("rgb({},{},{})", r, g, b),
        ColorVal::Cmyk(c, m, y, k) => {
            let (r, g, b) = cmyk_to_rgb(*c, *m, *y, *k);
            format!("rgb({},{},{})", r, g, b)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pgml::ast::{Block, Document, InlineSpan};

    fn make_doc(blocks: Vec<Block>) -> Document {
        Document::new("Test".to_string()).with_blocks(blocks)
    }

    fn make_inline(text: &str) -> Vec<InlineSpan> {
        vec![InlineSpan::new(text.to_string())]
    }

    #[test]
    fn test_html_heading() {
        let doc = make_doc(vec![
            Block::new(BlockType::Heading {
                level: 1,
                inline: make_inline("Title"),
            }),
            Block::new(BlockType::Heading {
                level: 3,
                inline: make_inline("Sub"),
            }),
        ]);
        let html = HtmlRenderer.render(&doc).unwrap();
        assert!(html.contains("<h1>"));
        assert!(html.contains("</h1>"));
        assert!(html.contains("<h3>Sub</h3>"));
    }

    #[test]
    fn test_html_paragraph() {
        let doc = make_doc(vec![Block::new(BlockType::Paragraph {
            inline: make_inline("Hello, PGML!"),
        })]);
        let html = HtmlRenderer.render(&doc).unwrap();
        assert!(html.contains("<p>Hello, PGML!</p>"));
    }

    #[test]
    fn test_html_code_block() {
        let doc = make_doc(vec![Block::new(BlockType::CodeBlock {
            language: Some("rust".to_string()),
            code: "fn main() {}".to_string(),
        })]);
        let html = HtmlRenderer.render(&doc).unwrap();
        assert!(html.contains("<pre><code class=\"language-rust\">"));
        assert!(html.contains("fn main()"));
    }

    #[test]
    fn test_html_horizontal_rule() {
        let doc = make_doc(vec![Block::new(BlockType::HorizontalRule)]);
        let html = HtmlRenderer.render(&doc).unwrap();
        assert!(html.contains("<hr>"));
    }

    #[test]
    fn test_html_inline_styles() {
        use pgml::lexer::SpanAttr;
        let inline = vec![
            InlineSpan::new("Bold").with_attrs(vec![SpanAttr::Bold]),
            InlineSpan::new(" and "),
            InlineSpan::new("Italic").with_attrs(vec![SpanAttr::Italic]),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let html = HtmlRenderer.render(&doc).unwrap();
        assert!(html.contains("<strong>Bold</strong>"));
        assert!(html.contains("<em>Italic</em>"));
    }

    #[test]
    fn test_html_table() {
        let rows = vec![pgml::ast::TableRow::new(vec![pgml::ast::TableCell::new(
            make_inline("A1"),
        )])];
        let doc = make_doc(vec![Block::new(BlockType::Table { name: None, rows })]);
        let html = HtmlRenderer.render(&doc).unwrap();
        assert!(html.contains("<table>"));
        assert!(html.contains("<td>A1</td>"));
    }

    #[test]
    fn test_html_table_caption_inside_table() {
        let rows = vec![pgml::ast::TableRow::new(vec![pgml::ast::TableCell::new(
            make_inline("A1"),
        )])];
        let doc = make_doc(vec![Block::new(BlockType::Table {
            name: Some("My Table".to_string()),
            rows,
        })]);
        let html = HtmlRenderer.render(&doc).unwrap();
        // Why: caption은 table의 첫 자식이어야 유효 (T5)
        assert!(
            html.contains("<table>\n<caption>My Table</caption>"),
            "caption must be the first child of <table>: {html}"
        );
    }

    #[test]
    fn test_html_footnote_anchor_matches_reference() {
        use pgml::lexer::SpanAttr;
        let body = Block::new(BlockType::Paragraph {
            inline: vec![InlineSpan::new("note").with_attrs(vec![SpanAttr::FootnoteRef(1)])],
        });
        let footnote = Block::new(BlockType::Footnote {
            label: None,
            children: vec![Block::new(BlockType::Paragraph {
                inline: make_inline("the note"),
            })],
        });
        let doc = make_doc(vec![body, footnote]);
        let html = HtmlRenderer.render(&doc).unwrap();
        // Why: 참조 앵커와 각주 앵커 id가 일치해야 클릭 시 이동 가능 (T6)
        assert!(
            html.contains("href=\"#fn1\""),
            "reference anchor missing: {html}"
        );
        assert!(
            html.contains("id=\"fn1\""),
            "footnote anchor id missing: {html}"
        );
    }
}
