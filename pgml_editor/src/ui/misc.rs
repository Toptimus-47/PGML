//! HorizontalRule (`---`) 및 Footnote (`[fn]`~`[/fn]`) 블록 렌더러.
//!
//! [`UIRenderer`](super::super::ui_renderer::UIRenderer)의 dispatch 함수에서 호출된다.

use pgml::ast::{Block, BlockType};
use crate::process_line::ProcessedLine;
use crate::ui_renderer::empty_processed_line;

/// HorizontalRule 블록이 차지하는 raw_lines 라인 수.
pub fn hr_raw_line_count(_block: &Block) -> usize {
    1
}

/// Footnote 블록이 차지하는 raw_lines 라인 수.
pub fn footnote_raw_line_count(_block: &Block) -> usize {
    1
}

/// HorizontalRule 블록을 `ProcessedLine`으로 변환 (raw_lines-aware).
pub fn render_hr_block(
    _block: &Block,
    _raw: &dyn Fn(usize) -> String,
    _count: usize,
) -> Vec<ProcessedLine> {
    vec![ProcessedLine {
        rich_text: String::new(),
        clean_text: String::new(),
        spans: Vec::new(),
        header_level: 0,
        is_special: true,
        is_comment: false,
        is_table_content: false,
        is_table_start: false,
        is_code_block: false,
        is_code_start: false,
        is_code_content: false,
        is_hr: true,
        table_title: String::new(),
        table_rows: Vec::new(),
        code_content: String::new(),
        is_unordered_list: false,
        is_ordered_list: false,
        ordered_list_index: 0,
        is_blockquote: false,
    }]
}

/// Footnote 블록을 `ProcessedLine`으로 변환 (raw_lines-aware).
pub fn render_footnote_block(
    block: &Block,
    _raw: &dyn Fn(usize) -> String,
    _count: usize,
) -> Vec<ProcessedLine> {
    if let BlockType::Footnote { label, children } = &block.kind {
        let label_text = label
            .as_ref()
            .map(|l| format!("[fn {}]", l))
            .unwrap_or_else(|| "[fn]".to_string());
        let mut text = label_text;
        for child in children {
            if let BlockType::Paragraph { inline } = &child.kind {
                let t: String = inline.iter().map(|s| s.text.as_str()).collect();
                if !t.is_empty() {
                    text.push(' ');
                    text.push_str(&t);
                }
            }
        }
        vec![ProcessedLine {
            rich_text: String::new(),
            clean_text: text,
            spans: Vec::new(),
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
            is_blockquote: false,
        }]
    } else {
        vec![empty_processed_line("")]
    }
}

/// HorizontalRule 블록을 `lines`에 추가 (AST-only).
pub fn hr_block_to_lines(_block: &Block, lines: &mut Vec<ProcessedLine>) {
    lines.push(ProcessedLine {
        rich_text: String::new(),
        clean_text: String::new(),
        spans: Vec::new(),
        header_level: 0,
        is_special: true,
        is_comment: false,
        is_table_content: false,
        is_table_start: false,
        is_code_block: false,
        is_code_start: false,
        is_code_content: false,
        is_hr: true,
        table_title: String::new(),
        table_rows: Vec::new(),
        code_content: String::new(),
        is_unordered_list: false,
        is_ordered_list: false,
        ordered_list_index: 0,
        is_blockquote: false,
    });
}

/// Footnote 블록을 `lines`에 추가 (AST-only).
pub fn footnote_block_to_lines(block: &Block, lines: &mut Vec<ProcessedLine>) {
    if let BlockType::Footnote { label, children } = &block.kind {
        let label_text = label
            .as_ref()
            .map(|l| format!("[fn {}]", l))
            .unwrap_or_else(|| "[fn]".to_string());
        let mut text = label_text;
        for child in children {
            if let BlockType::Paragraph { inline } = &child.kind {
                let t: String = inline.iter().map(|s| s.text.as_str()).collect();
                if !t.is_empty() {
                    text.push(' ');
                    text.push_str(&t);
                }
            }
        }
        lines.push(ProcessedLine {
            rich_text: String::new(),
            clean_text: text,
            spans: Vec::new(),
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
            is_blockquote: false,
        });
    }
}
