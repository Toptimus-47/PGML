//! BlockQuote (`[BQ]`~`[/BQ]`) 블록 렌더러.
//!
//! children 블록의 재귀 렌더링을 위해 [`super::block_to_lines`]를 호출한다.
//! [`UIRenderer`](super::super::ui_renderer::UIRenderer)의 dispatch 함수에서 호출된다.

use pgml::ast::{Block, BlockType};
use crate::process_line::ProcessedLine;
use crate::ui_renderer::{empty_processed_line, inline_spans_to_span_data};

/// BlockQuote 블록이 차지하는 raw_lines 라인 수.
pub fn quote_raw_line_count(block: &Block) -> usize {
    if let BlockType::BlockQuote { children } = &block.kind {
        let mut total = 0;
        for child in children {
            total += super::block_raw_line_count(child);
        }
        total.max(1)
    } else {
        1
    }
}

/// BlockQuote 블록을 `ProcessedLine` 목록으로 변환 (raw_lines-aware).
pub fn render_quote_block(
    block: &Block,
    raw: &dyn Fn(usize) -> String,
    _count: usize,
) -> Vec<ProcessedLine> {
    if let BlockType::BlockQuote { children } = &block.kind {
        let mut result = Vec::new();
        let mut child_offset = 0;
        for child in children {
            let child_count = super::block_raw_line_count(child);
            let child_raw = |offset: usize| -> String {
                raw(child_offset + offset)
            };
            let child_lines = super::render_block_with_raw(child, &child_raw, child_count);
            for cl in child_lines {
                let mut pl = cl;
                pl.is_blockquote = true;
                pl.is_special = true;
                result.push(pl);
            }
            child_offset += child_count;
        }
        result
    } else {
        vec![empty_processed_line("")]
    }
}

/// BlockQuote 블록을 `lines`에 추가 (AST-only).
pub fn quote_block_to_lines(block: &Block, lines: &mut Vec<ProcessedLine>) {
    if let BlockType::BlockQuote { children } = &block.kind {
        for child in children {
            match &child.kind {
                BlockType::Paragraph { inline } => {
                    let spans = inline_spans_to_span_data(inline);
                    let clean_text: String = inline.iter().map(|s| s.text.as_str()).collect();
                    lines.push(ProcessedLine {
                        rich_text: String::new(),
                        clean_text,
                        spans,
                        header_level: 0,
                        is_special: true,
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
                        is_blockquote: true,
                    });
                }
                _ => {
                    super::block_to_lines(child, lines);
                }
            }
        }
    }
}
