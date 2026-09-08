//! AST → PDF 렌더러 (`pgml-renderer-pdf-001`).
//!
//! [`crate::Renderer`] 트레이트를 구현하며, AST [`Document`](pgml::ast::Document)를
//! PDF 바이트(`Vec<u8>`)로 변환한다.
//!
//! [`printpdf`] 크레이트를 사용하며, [`crate::config::Preferences::font_paths`]에서
//! 시스템 폰트를 로드한다. 헤더 레벨에 따라 폰트 크기가 자동 조절된다.

use printpdf::*;
use crate::config;
use pgml::error::RenderError;
use pgml::ast::{Block, BlockType, Document};
use pgml::Renderer;

/// AST → PDF 바이트 변환기.
pub struct PdfRenderer;

impl Renderer for PdfRenderer {
    type Output = Vec<u8>;

    fn render(&self, doc: &Document) -> Result<Self::Output, RenderError> {
        let mut doc_pdf = PdfDocument::new(&doc.metadata.title);

        // 폰트 로드
        let prefs = config::load_preferences();
        let font_handle = load_font(&mut doc_pdf, &prefs.font_paths)?;

        // 페이지 설정
        let margin_left = Mm(20.0);
        let line_height = Mm(6.0);
        let page_bottom_limit = Mm(25.0);
        let mut current_y = Mm(270.0);

        let mut pages = Vec::new();
        let mut current_ops = Vec::new();

        current_ops.push(Op::StartTextSection);

        for block in &doc.blocks {
            let (text_lines, font_size) = block_to_pdf_lines(block);

            for text_line in &text_lines {
                if current_y < page_bottom_limit {
                    current_ops.push(Op::EndTextSection);
                    pages.push(PdfPage::new(Mm(210.0), Mm(297.0), current_ops));
                    current_ops = Vec::new();
                    current_ops.push(Op::StartTextSection);
                    current_y = Mm(270.0);
                }

                current_ops.push(Op::SetFont {
                    font: font_handle.clone(),
                    size: Pt(font_size),
                });
                current_ops.push(Op::SetTextCursor {
                    pos: Point::new(margin_left, current_y),
                });
                current_ops.push(Op::ShowText {
                    items: vec![TextItem::Text(text_line.clone())],
                });
                current_y -= line_height;
            }

            // 블록 간 여백
            current_y -= Mm(2.0);
        }

        // 마지막 페이지 마감
        current_ops.push(Op::EndTextSection);
        pages.push(PdfPage::new(Mm(210.0), Mm(297.0), current_ops));

        doc_pdf.with_pages(pages);
    
        // PDF 저장 → 바이트 벡터
        let mut warnings = Vec::new();
        let bytes = doc_pdf.save(&PdfSaveOptions::default(), &mut warnings);
        Ok(bytes)
    }
}

/// PDF에 사용할 폰트를 로드한다. 시스템 폰트가 없으면 Helvetica 폴백.
fn load_font(
    doc: &mut PdfDocument,
    font_paths: &[String],
) -> Result<ops::PdfFontHandle, RenderError> {
    for path in font_paths {
        let p = std::path::Path::new(path);
        if p.exists() {
            let bytes = std::fs::read(path)
                .map_err(|e| RenderError::FontLoadFailed {
                    path: path.clone(),
                    reason: e.to_string(),
                })?;
            let mut warnings = Vec::new();
            if let Some(parsed) = ParsedFont::from_bytes(&bytes, 0, &mut warnings) {
                let font_id = doc.add_font(&parsed);
                return Ok(ops::PdfFontHandle::External(font_id));
            }
        }
    }
    // 폴백: 빌트인 Helvetica
    Ok(ops::PdfFontHandle::Builtin(BuiltinFont::Helvetica))
}

/// 블록을 PDF 텍스트 라인 목록으로 변환한다.
/// 반환값: (text_lines, font_size)
fn block_to_pdf_lines(block: &Block) -> (Vec<String>, f32) {
    match &block.kind {
        BlockType::Heading { level, inline } => {
            let font_size = match level {
                1 => 24.0,
                2 => 20.0,
                3 => 16.0,
                4 => 14.0,
                _ => 12.0,
            };
            let text = inline.iter().map(|s| s.text.as_str()).collect::<String>();
            (vec![text], font_size)
        }
        BlockType::Paragraph { inline } => {
            let text = inline.iter().map(|s| s.text.as_str()).collect::<String>();
            (vec![text], 11.0)
        }
        BlockType::CodeBlock { language: _, code } => {
            let lines: Vec<String> = code.lines().map(|l| l.to_string()).collect();
            (lines, 9.0)
        }
        BlockType::BlockQuote { children } => {
            let mut lines = Vec::new();
            for child in children {
                if let BlockType::Paragraph { inline } = &child.kind {
                    let text = inline.iter().map(|s| s.text.as_str()).collect::<String>();
                    lines.push(format!("> {}", text));
                }
            }
            (lines, 11.0)
        }
        BlockType::List { ordered, items } => {
            let mut lines = Vec::new();
            for (i, item) in items.iter().enumerate() {
                let prefix = if *ordered {
                    format!("{}. ", i + 1)
                } else {
                    "- ".to_string()
                };
                let text: String = item
                    .children
                    .iter()
                    .map(|c| {
                        if let BlockType::Paragraph { inline } = &c.kind {
                            inline.iter().map(|s| s.text.as_str()).collect::<String>()
                        } else {
                            String::new()
                        }
                    })
                    .collect();
                lines.push(format!("{}{}", prefix, text));
            }
            (lines, 11.0)
        }
        BlockType::Table { name, rows } => {
            let mut lines = Vec::new();
            if let Some(title) = name
                && !title.is_empty() {
                    lines.push(format!("[Table: {}]", title));
                }
            for row in rows {
                let cells: Vec<&str> = row.cells.iter().map(|c| {
                    c.inline.first().map(|s| s.text.as_str()).unwrap_or("")
                }).collect();
                lines.push(cells.join("\t"));
            }
            (lines, 10.0)
        }
        BlockType::HorizontalRule => {
            (vec!["────────────────────────────────".to_string()], 8.0)
        }
        BlockType::Footnote { label, children } => {
            let label_text = label
                .as_ref()
                .map(|l| format!("[{}]", l))
                .unwrap_or_else(|| "[fn]".to_string());
            let mut lines = Vec::new();
            for child in children {
                if let BlockType::Paragraph { inline } = &child.kind {
                    let text = inline.iter().map(|s| s.text.as_str()).collect::<String>();
                    lines.push(format!("{} {}", label_text, text));
                }
            }
            (lines, 10.0)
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
    fn test_pdf_render_returns_bytes() {
        let doc = make_doc(vec![
            Block::new(BlockType::Heading { level: 1, inline: make_inline("Test Doc") }),
            Block::new(BlockType::Paragraph { inline: make_inline("Hello, World!") }),
        ]);
        let result = PdfRenderer.render(&doc);
        assert!(result.is_ok());
        let bytes = result.unwrap();
        assert!(!bytes.is_empty(), "PDF bytes should not be empty");
        assert!(bytes.starts_with(b"%PDF"), "Should start with PDF signature");
    }

    #[test]
    fn test_pdf_heading_sizes() {
        let doc = make_doc(vec![
            Block::new(BlockType::Heading { level: 1, inline: make_inline("H1") }),
            Block::new(BlockType::Heading { level: 3, inline: make_inline("H3") }),
            Block::new(BlockType::Heading { level: 6, inline: make_inline("H6") }),
        ]);
        let result = PdfRenderer.render(&doc);
        assert!(result.is_ok());
    }

    #[test]
    fn test_pdf_table() {
        let rows = vec![
            pgml::ast::TableRow::new(vec![
                pgml::ast::TableCell::new(make_inline("A1")),
                pgml::ast::TableCell::new(make_inline("B1")),
            ]),
        ];
        let doc = make_doc(vec![
            Block::new(BlockType::Table { name: Some("Test".to_string()), rows }),
        ]);
        let result = PdfRenderer.render(&doc);
        assert!(result.is_ok());
    }

    #[test]
    fn test_pdf_code_block() {
        let doc = make_doc(vec![
            Block::new(BlockType::CodeBlock {
                language: Some("rust".to_string()),
                code: "fn main() {\n    println!(\"hello\");\n}".to_string(),
            }),
        ]);
        let result = PdfRenderer.render(&doc);
        assert!(result.is_ok());
    }

    #[test]
    fn test_pdf_empty_document() {
        let doc = Document::new("Empty".to_string());
        let result = PdfRenderer.render(&doc);
        assert!(result.is_ok());
    }
}
