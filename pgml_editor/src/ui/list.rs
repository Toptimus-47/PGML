//! List (unordered `- ` / ordered `#. `) 블록 렌더러.
//!
//! [`UIRenderer`](super::super::ui_renderer::UIRenderer)의 dispatch 함수에서 호출된다.

use pgml::ast::{Block, BlockType};
use crate::process_line::ProcessedLine;
use crate::ui_renderer::inline_spans_to_span_data;

/// List 블록이 차지하는 raw_lines 라인 수.
pub fn list_raw_line_count(block: &Block) -> usize {
    if let BlockType::List { items, .. } = &block.kind {
        items.len().max(1)
    } else {
        1
    }
}

/// List 블록을 `ProcessedLine` 목록으로 변환 (raw_lines-aware).
pub fn render_list_block(
    block: &Block,
    _raw: &dyn Fn(usize) -> String,
    _count: usize,
) -> Vec<ProcessedLine> {
    if let BlockType::List { ordered, items } = &block.kind {
        items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let all_inline: Vec<_> = item
                    .children
                    .iter()
                    .flat_map(|c| {
                        if let BlockType::Paragraph { inline } = &c.kind {
                            inline.clone()
                        } else {
                            Vec::new()
                        }
                    })
                    .collect();
                let spans = inline_spans_to_span_data(&all_inline);
                let clean_text: String = all_inline.iter().map(|s| s.text.as_str()).collect();
                ProcessedLine {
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
                    is_unordered_list: !ordered,
                    is_ordered_list: *ordered,
                    ordered_list_index: if *ordered { (i + 1) as i32 } else { 0 },
                    is_blockquote: false,
                }
            })
            .collect()
    } else {
        Vec::new()
    }
}

/// List 블록을 `lines`에 추가 (AST-only).
pub fn list_block_to_lines(block: &Block, lines: &mut Vec<ProcessedLine>) {
    if let BlockType::List { ordered, items } = &block.kind {
        for (i, item) in items.iter().enumerate() {
            let all_inline: Vec<_> = item
                .children
                .iter()
                .flat_map(|c| {
                    if let BlockType::Paragraph { inline } = &c.kind {
                        inline.clone()
                    } else {
                        Vec::new()
                    }
                })
                .collect();
            let spans = inline_spans_to_span_data(&all_inline);
            let clean_text: String = all_inline.iter().map(|s| s.text.as_str()).collect();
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
                is_unordered_list: !ordered,
                is_ordered_list: *ordered,
                ordered_list_index: if *ordered { (i + 1) as i32 } else { 0 },
                is_blockquote: false,
            });
        }
    }
}
