//! AST → UI(Vec<ProcessedLine>) 렌더러 (`pgml-renderer-ui-001`).
//!
//! [`crate::Renderer`] 트레이트를 구현하며, AST [`Document`](pgml::ast::Document)를
//! Slint UI에서 사용하는 [`ProcessedLine`](crate::process_line::ProcessedLine) 목록으로 변환한다.
//!
//! # 라인 매핑 전략
//!
//! [`render_with_raw_lines()`](UIRenderer::render_with_raw_lines)는 raw_lines의 각 라인에
//! 정확히 하나의 `ProcessedLine`을 매핑한다. 이렇게 하면 raw_lines와 processed_lines의 길이가
//! 항상 일치하여 UI에서 줄 밀림이 발생하지 않는다.
//!
//! 블록별 라인 소비 규칙:
//! - Heading(h1~h6) → 1라인
//! - Paragraph → SourceSpan.start_line 기준 분할 (n줄 → n라인)
//! - CodeBlock → 1라인 (코드는 code_content에 저장)
//! - BlockQuote → 자식 블록 수만큼
//! - List → 항목 수만큼
//! - Table → [TL] 1 + 데이터 rows + [/TBL] 1 = 2 + rows.len()
//! - HorizontalRule → 1라인
//! - Footnote → 1라인

use pgml::error::RenderError;
use pgml::ast::{Block, Document, InlineSpan};
use pgml::lexer::{ColorVal, SpanAttr};
use crate::process_line::ProcessedLine;
use pgml::renderer::SpanData;
use pgml::Renderer;

/// AST → `Vec<ProcessedLine>` 변환기.
pub struct UIRenderer;

impl UIRenderer {
    /// raw_lines의 각 라인에 정확히 하나의 `ProcessedLine`을 매핑한다.
    ///
    /// 각 raw_line을 해당 AST 블록에 SourceSpan.start_line 기준으로 매핑한다.
    /// 블록이 없는 라인(빈 줄, 주석 등)은 기본 ProcessedLine으로 채워,
    /// raw_lines와 반환값의 길이가 항상 일치한다.
    pub fn render_with_raw_lines(&self, doc: &Document, raw_lines: &[String]) -> Vec<ProcessedLine> {
        let mut lines: Vec<ProcessedLine> = Vec::new();
        let mut next_free_line: usize = 0; // start_line=0 블록을 위한 순차 위치

        // 블록별 시작 라인 결정: SourceSpan.start_line 우선, 없으면 순차 배치
        struct BlockPos {
            start_line: usize, // 1-based raw line number
            count: usize,
        }
        let mut positions: Vec<BlockPos> = Vec::with_capacity(doc.blocks.len());

        for block in &doc.blocks {
            let count = block_raw_line_count(block);
            let sl = block.span.start_line as usize;
            let start_line = if sl > 0 && sl <= raw_lines.len() {
                sl
            } else {
                // start_line=0 (programmatic): 다음 사용 가능한 위치에 배치
                next_free_line + 1
            };
            positions.push(BlockPos { start_line, count });
            next_free_line = start_line + count - 1;
        }

        // raw_lines를 순회하며 각 라인에 ProcessedLine 매핑
        let mut line_no: usize = 0; // 0-based
        let mut bi: usize = 0; // block index

        while line_no < raw_lines.len() {
            let current_1based = line_no + 1;

            // 현재 라인이 블록의 시작 라인인지 확인
            if bi < positions.len() && positions[bi].start_line == current_1based {
                let count = positions[bi].count;
                let mut block_lines = block_to_lines_with_raw(
                    &doc.blocks[bi], raw_lines, line_no, count,
                );

                // count보다 부족한 경우 빈 줄로 채움
                while block_lines.len() < count {
                    let offset = block_lines.len();
                    let raw = raw_lines.get(line_no + offset).cloned().unwrap_or_default();
                    block_lines.push(empty_processed_line(&raw));
                }

                // count보다 많은 경우 자름
                block_lines.truncate(count);

                lines.append(&mut block_lines);
                line_no += count;
                bi += 1;
            } else {
                // 블록에 속하지 않는 라인 (빈 줄, 주석 등)
                lines.push(empty_processed_line(&raw_lines[line_no]));
                line_no += 1;
            }
        }

        lines
    }
}

impl Renderer for UIRenderer {
    type Output = Vec<ProcessedLine>;

    fn render(&self, doc: &Document) -> Result<Self::Output, RenderError> {
        let mut lines = Vec::new();
        for block in &doc.blocks {
            block_to_lines(block, &mut lines);
        }
        Ok(lines)
    }
}

/// 블록이 raw_lines에서 차지하는 라인 수를 반환한다.
fn block_raw_line_count(block: &Block) -> usize {
    crate::ui::block_raw_line_count(block)
}

/// 블록이 차지하는 raw_lines 범위의 각 라인에 대해 ProcessedLine을 생성한다.
fn block_to_lines_with_raw(
    block: &Block,
    raw_lines: &[String],
    raw_idx: usize,
    count: usize,
) -> Vec<ProcessedLine> {
    let raw = |offset: usize| -> String {
        raw_lines.get(raw_idx + offset).cloned().unwrap_or_default()
    };
    crate::ui::render_block_with_raw(block, &raw, count)
}

/// 기본값으로 채워진 빈 ProcessedLine을 생성한다.
pub(crate) fn empty_processed_line(clean_text: &str) -> ProcessedLine {
    ProcessedLine {
        rich_text: String::new(),
        clean_text: clean_text.to_string(),
        spans: Vec::new(),
        header_level: 0,
        is_special: false,
        is_comment: false,
        is_table_content: false,
        is_table_start: false,
        is_code_block: false,
        is_code_start: false,
        is_code_content: false,
        is_hr: false,
        table_title: String::new(),
        table_rows: Vec::new(),
        code_content: String::new(),
        is_unordered_list: false,
        is_ordered_list: false,
        ordered_list_index: 0,
        is_blockquote: false,
    }
}

/// 단일 블록을 1개 이상의 `ProcessedLine`으로 변환하여 `lines`에 추가한다.
/// (AST 기반, raw_lines 비의존 — Renderer trait impl에서 사용)
fn block_to_lines(block: &Block, lines: &mut Vec<ProcessedLine>) {
    crate::ui::block_to_lines(block, lines)
}

/// InlineSpan 벡터를 SourceSpan.start_line 기준으로 여러 그룹으로 분할한다.
pub(crate) fn split_inline_by_lines(inline: &[InlineSpan]) -> Vec<Vec<InlineSpan>> {
    if inline.is_empty() {
        return Vec::new();
    }

    let mut groups: Vec<Vec<InlineSpan>> = Vec::new();
    let mut current: Vec<InlineSpan> = Vec::new();
    let mut last_line: u32 = 0;

    for span in inline {
        let sl = span.span.start_line;
        if sl != 0 && sl != last_line && !current.is_empty() {
            groups.push(std::mem::take(&mut current));
        }
        current.push(span.clone());
        if sl != 0 {
            last_line = sl;
        }
    }
    if !current.is_empty() {
        groups.push(current);
    }

    // 각 그룹 끝의 공백 줄바꿈 마커 제거
    for group in &mut groups {
        while let Some(last) = group.last() {
            if last.text.trim().is_empty() && group.len() > 1 {
                group.pop();
            } else {
                break;
            }
        }
    }
    groups.retain(|g| !g.is_empty());
    groups
}

/// `SpanAttr` 벡터를 `SpanData` 목록으로 변환한다.
pub(crate) fn inline_spans_to_span_data(inline: &[InlineSpan]) -> Vec<SpanData> {
    inline.iter().map(|s| {
        let mut bold = false;
        let mut italic = false;
        let mut underline = false;
        let mut strikethrough = false;
        let mut has_color = false;
        let mut color = String::new();

        for attr in &s.attrs {
            match attr {
                SpanAttr::Bold => bold = true,
                SpanAttr::Italic => italic = true,
                SpanAttr::Underline => underline = true,
                SpanAttr::Strikethrough => strikethrough = true,
                SpanAttr::Color(cv) => {
                    has_color = true;
                    color = color_val_to_string(cv);
                }
                SpanAttr::Highlight
                | SpanAttr::FootnoteRef(_)
                | SpanAttr::Link(_)
                | SpanAttr::Image { .. } => {}
            }
        }

        SpanData {
            text: s.text.clone(),
            bold,
            italic,
            underline,
            strikethrough,
            has_color,
            color,
        }
    }).collect()
}

/// `ColorVal`을 CSS 스타일 색상 문자열로 변환한다.
fn color_val_to_string(cv: &ColorVal) -> String {
    match cv {
        ColorVal::Named(name) => name.clone(),
        ColorVal::Hex(hex) => format!("#{}", hex),
        ColorVal::Rgb(r, g, b) => format!("rgb({},{},{})", r, g, b),
        ColorVal::Cmyk(c, m, y, k) => format!("cmyk({}%,{}%,{}%,{}%)", c, m, y, k),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pgml::ast::{Block, BlockType, Document, InlineSpan};
    use pgml::lexer::SpanAttr;

    fn make_doc(blocks: Vec<Block>) -> Document {
        Document::new("Test".to_string()).with_blocks(blocks)
    }

    fn make_inline(text: &str) -> Vec<InlineSpan> {
        vec![InlineSpan::new(text.to_string())]
    }

    fn render_ui(doc: &Document) -> Vec<ProcessedLine> {
        UIRenderer.render(doc).expect("UI render should succeed")
    }

    #[test]
    fn test_render_heading() {
        let doc = make_doc(vec![
            Block::new(BlockType::Heading { level: 1, inline: make_inline("Title") }),
            Block::new(BlockType::Heading { level: 3, inline: make_inline("Subtitle") }),
        ]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].header_level, 1);
        assert_eq!(lines[0].clean_text, "Title");
        assert_eq!(lines[1].header_level, 3);
    }

    #[test]
    fn test_render_paragraph() {
        let doc = make_doc(vec![
            Block::new(BlockType::Paragraph { inline: make_inline("Hello, PGML!") }),
        ]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 1);
        assert!(!lines[0].is_special);
        assert_eq!(lines[0].clean_text, "Hello, PGML!");
    }

    #[test]
    fn test_render_multiline_paragraph() {
        let inline = vec![
            InlineSpan::new("첫 번째 줄").with_span(pgml::ast::SourceSpan { start_line: 1, start_col: 0, end_line: 1, end_col: 0 }),
            InlineSpan::new(" ").with_span(pgml::ast::SourceSpan { start_line: 1, start_col: 0, end_line: 1, end_col: 0 }),
            InlineSpan::new("두 번째 줄").with_span(pgml::ast::SourceSpan { start_line: 2, start_col: 0, end_line: 2, end_col: 0 }),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 2, "두 줄로 분할되어야 함");
        assert_eq!(lines[0].clean_text, "첫 번째 줄");
        assert_eq!(lines[1].clean_text, "두 번째 줄");
    }

    #[test]
    fn test_render_code_block() {
        let doc = make_doc(vec![
            Block::new(BlockType::CodeBlock {
                language: Some("rust".to_string()),
                code: "fn main() {}".to_string(),
            }),
        ]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].is_code_start);
        assert!(lines[0].code_content.contains("fn main()"));
    }

    #[test]
    fn test_render_horizontal_rule() {
        let doc = make_doc(vec![Block::new(BlockType::HorizontalRule)]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].is_hr);
    }

    #[test]
    fn test_render_unordered_list() {
        let items = vec![
            pgml::ast::ListItem::new(vec![
                Block::new(BlockType::Paragraph { inline: make_inline("Item 1") }),
            ]),
            pgml::ast::ListItem::new(vec![
                Block::new(BlockType::Paragraph { inline: make_inline("Item 2") }),
            ]),
        ];
        let doc = make_doc(vec![Block::new(BlockType::List { ordered: false, items })]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].is_unordered_list);
        assert!(!lines[0].is_ordered_list);
        assert_eq!(lines[0].clean_text, "Item 1");
        // spans가 비어 있지 않은지 검증 (회귀 방지)
        assert!(!lines[0].spans.is_empty(), "List item spans must not be empty");
        assert_eq!(lines[0].spans[0].text, "Item 1");
        assert!(!lines[0].spans[0].bold);
    }

    #[test]
    fn test_render_ordered_list() {
        let items = vec![
            pgml::ast::ListItem::new(vec![
                Block::new(BlockType::Paragraph { inline: make_inline("First") }),
            ]),
        ];
        let doc = make_doc(vec![Block::new(BlockType::List { ordered: true, items })]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].is_ordered_list);
        assert_eq!(lines[0].ordered_list_index, 1);
        // spans가 비어 있지 않은지 검증 (회귀 방지)
        assert!(!lines[0].spans.is_empty(), "List item spans must not be empty");
        assert_eq!(lines[0].spans[0].text, "First");
    }

    #[test]
    fn test_render_list_with_inline_formatting() {
        // 굵게(Bold) 서식이 포함된 리스트 항목
        let inline = vec![
            InlineSpan::new("Bold ").with_attrs(vec![SpanAttr::Bold]),
            InlineSpan::new("and Normal"),
        ];
        let items = vec![
            pgml::ast::ListItem::new(vec![
                Block::new(BlockType::Paragraph { inline }),
            ]),
        ];
        let doc = make_doc(vec![Block::new(BlockType::List { ordered: false, items })]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].is_unordered_list);
        assert_eq!(lines[0].spans.len(), 2, "Inline spans must be preserved");
        assert!(lines[0].spans[0].bold, "First span should be bold");
        assert!(!lines[0].spans[1].bold, "Second span should not be bold");
        assert_eq!(lines[0].clean_text, "Bold and Normal");
    }

    #[test]
    fn test_render_blockquote() {
        let doc = make_doc(vec![
            Block::new(BlockType::BlockQuote {
                children: vec![
                    Block::new(BlockType::Paragraph { inline: make_inline("인용문입니다.") }),
                ],
            }),
        ]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].is_blockquote);
    }

    #[test]
    fn test_render_table() {
        let rows = vec![
            pgml::ast::TableRow::new(vec![
                pgml::ast::TableCell::new(make_inline("A1")),
                pgml::ast::TableCell::new(make_inline("B1")),
            ]),
        ];
        let doc = make_doc(vec![
            Block::new(BlockType::Table { name: Some("TestTable".to_string()), rows }),
        ]);
        let lines = render_ui(&doc);
        assert!(lines.len() >= 3);
        assert!(lines[0].is_table_start);
        assert_eq!(lines[0].table_title, "TestTable");
        assert!(lines[1].is_table_content);
    }

    #[test]
    fn test_render_inline_spans() {
        let inline = vec![
            InlineSpan::new("Bold ").with_attrs(vec![SpanAttr::Bold]),
            InlineSpan::new("Italic ").with_attrs(vec![SpanAttr::Italic]),
            InlineSpan::new("Normal"),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let lines = render_ui(&doc);
        assert_eq!(lines[0].spans.len(), 3);
        assert!(lines[0].spans[0].bold);
        assert!(!lines[0].spans[0].italic);
        assert!(lines[0].spans[1].italic);
        assert!(!lines[0].spans[1].bold);
        assert!(!lines[0].spans[2].bold);
        assert!(!lines[0].spans[2].italic);
    }

    #[test]
    fn test_color_conversion() {
        let inline = vec![
            InlineSpan::new("Red text").with_attrs(vec![
                SpanAttr::Color(ColorVal::Named("red".to_string())),
            ]),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let lines = render_ui(&doc);
        assert!(lines[0].spans[0].has_color);
        assert_eq!(lines[0].spans[0].color, "red");
    }

    #[test]
    fn test_footnote_rendered_as_special_line() {
        let doc = make_doc(vec![
            Block::new(BlockType::Footnote {
                label: Some("note1".to_string()),
                children: vec![
                    Block::new(BlockType::Paragraph { inline: make_inline("각주 내용") }),
                ],
            }),
        ]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].is_special);
        assert!(lines[0].clean_text.contains("각주 내용"));
    }

    #[test]
    fn test_render_with_raw_lines_parity() {
        // render_with_raw_lines는 raw_lines와 같은 길이의 Vec을 반환해야 함
        let doc = make_doc(vec![
            Block::new(BlockType::Heading { level: 1, inline: make_inline("Title") }),
            Block::new(BlockType::Paragraph { inline: make_inline("Hello") }),
        ]);
        let raw = vec!["[H1] Title".to_string(), "Hello".to_string()];
        let result = UIRenderer.render_with_raw_lines(&doc, &raw);
        assert_eq!(result.len(), raw.len(), "길이가 일치해야 함");
    }

    #[test]
    fn test_render_with_raw_lines_extra_raw() {
        // raw_lines가 블록보다 많으면 남은 라인은 기본 ProcessedLine으로 채워짐
        let doc = make_doc(vec![
            Block::new(BlockType::Heading { level: 1, inline: make_inline("Title") }),
        ]);
        let raw = vec!["[H1] Title".to_string(), "extra line".to_string()];
        let result = UIRenderer.render_with_raw_lines(&doc, &raw);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].header_level, 1);
        assert_eq!(result[1].header_level, 0); // extra line은 기본값
    }

    #[test]
    fn test_block_raw_line_count_table() {
        let rows = vec![
            pgml::ast::TableRow::new(vec![
                pgml::ast::TableCell::new(make_inline("A")),
            ]),
            pgml::ast::TableRow::new(vec![
                pgml::ast::TableCell::new(make_inline("B")),
            ]),
        ];
        let block = Block::new(BlockType::Table { name: None, rows });
        assert_eq!(block_raw_line_count(&block), 4); // 2 + 2 rows
    }
}
