//! CodeBlock (`[CD]`~`[/CD]`) 블록 렌더러.
//!
//! [`UIRenderer`](super::super::ui_renderer::UIRenderer)의 dispatch 함수에서 호출된다.

use pgml::ast::{Block, BlockType};
use crate::process_line::ProcessedLine;

/// CodeBlock 블록이 차지하는 raw_lines 라인 수.
pub fn code_raw_line_count(_block: &Block) -> usize {
    1
}

/// CodeBlock 블록을 `ProcessedLine`으로 변환 (raw_lines-aware).
pub fn render_code_block(
    block: &Block,
    _raw: &dyn Fn(usize) -> String,
    _count: usize,
) -> Vec<ProcessedLine> {
    if let BlockType::CodeBlock { language, code } = &block.kind {
        let lang_prefix = language
            .as_ref()
            .filter(|l| !l.is_empty())
            .map(|l| format!("[{}]", l))
            .unwrap_or_default();
        let code_content = if lang_prefix.is_empty() {
            code.clone()
        } else {
            format!("{}\n{}", lang_prefix, code)
        };
        vec![ProcessedLine {
            rich_text: String::new(),
            clean_text: String::new(),
            spans: Vec::new(),
            header_level: 0,
            is_special: true,
            is_comment: false,
            is_table_content: false,
            is_table_start: false,
            is_code_block: true,
            is_code_start: true,
            is_code_content: false,
            is_hr: false,
            table_title: String::new(),
            table_rows: Vec::new(),
            code_content,
            is_unordered_list: false,
            is_ordered_list: false,
            ordered_list_index: 0,
            is_blockquote: false,
        }]
    } else {
        vec![ProcessedLine {
            rich_text: String::new(),
            clean_text: String::new(),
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
        }]
    }
}

/// CodeBlock 블록을 `lines`에 추가 (AST-only).
pub fn code_block_to_lines(block: &Block, lines: &mut Vec<ProcessedLine>) {
    if let BlockType::CodeBlock { language, code } = &block.kind {
        let lang_prefix = language
            .as_ref()
            .filter(|l| !l.is_empty())
            .map(|l| format!("[{}]", l))
            .unwrap_or_default();
        let code_content = if lang_prefix.is_empty() {
            code.clone()
        } else {
            format!("{}\n{}", lang_prefix, code)
        };
        lines.push(ProcessedLine {
            rich_text: String::new(),
            clean_text: String::new(),
            spans: Vec::new(),
            header_level: 0,
            is_special: true,
            is_comment: false,
            is_table_content: false,
            is_table_start: false,
            is_code_block: true,
            is_code_start: true,
            is_code_content: false,
            is_hr: false,
            table_title: String::new(),
            table_rows: Vec::new(),
            code_content,
            is_unordered_list: false,
            is_ordered_list: false,
            ordered_list_index: 0,
            is_blockquote: false,
        });
    }
}
