//! Heading (`[H1]`~`[H6]`) 및 Paragraph 블록 렌더러.
//!
//! [`UIRenderer`](super::super::ui_renderer::UIRenderer)의 dispatch 함수에서 호출된다.

use pgml::ast::{Block, BlockType};
use crate::process_line::ProcessedLine;
use crate::ui_renderer::{
    empty_processed_line, inline_spans_to_span_data, split_inline_by_lines,
};

/// Heading 블록이 차지하는 raw_lines 라인 수.
pub fn heading_raw_line_count(_block: &Block) -> usize {
    1
}

/// Paragraph 블록이 차지하는 raw_lines 라인 수.
pub fn paragraph_raw_line_count(block: &Block) -> usize {
    if let BlockType::Paragraph { inline } = &block.kind {
        if inline.is_empty() {
            return 1;
        }
        let mut count = 1u32;
        let mut last_line = inline[0].span.start_line;
        for span in inline {
            let sl = span.span.start_line;
            if sl != 0 && sl != last_line {
                count += 1;
                last_line = sl;
            }
        }
        count as usize
    } else {
        1
    }
}

/// Heading 블록을 `ProcessedLine`으로 변환 (raw_lines-aware).
pub fn render_heading_block(
    block: &Block,
    _raw: &dyn Fn(usize) -> String,
    _count: usize,
) -> Vec<ProcessedLine> {
    if let BlockType::Heading { level, inline } = &block.kind {
        let spans = inline_spans_to_span_data(inline);
        let clean_text: String = inline.iter().map(|s| s.text.as_str()).collect();
        vec![ProcessedLine {
            rich_text: String::new(),
            clean_text,
            spans,
            header_level: *level as i32,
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
    } else {
        vec![empty_processed_line("")]
    }
}

/// Paragraph 블록을 `ProcessedLine` 목록으로 변환 (raw_lines-aware).
pub fn render_paragraph_block(
    block: &Block,
    _raw: &dyn Fn(usize) -> String,
    count: usize,
) -> Vec<ProcessedLine> {
    if let BlockType::Paragraph { inline } = &block.kind {
        if inline.is_empty() {
            return vec![empty_processed_line("")];
        }

        // SourceSpan.start_line 기준 그룹화
        let groups = split_inline_by_lines(inline);
        if groups.is_empty() {
            return vec![empty_processed_line("")];
        }

        let mut result: Vec<ProcessedLine> = groups
            .iter()
            .map(|group| {
                let span_data = inline_spans_to_span_data(group);
                let clean_text: String = group.iter().map(|s| s.text.as_str()).collect();
                ProcessedLine {
                    rich_text: String::new(),
                    clean_text,
                    spans: span_data,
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
            })
            .collect();

        // count보다 적게 생성된 경우 빈 줄로 채움
        while result.len() < count {
            result.push(empty_processed_line(""));
        }

        result
    } else {
        vec![empty_processed_line("")]
    }
}

/// Heading 블록을 `lines`에 추가 (AST-only).
pub fn heading_to_lines(block: &Block, lines: &mut Vec<ProcessedLine>) {
    if let BlockType::Heading { level, inline } = &block.kind {
        let spans = inline_spans_to_span_data(inline);
        let clean_text: String = inline.iter().map(|s| s.text.as_str()).collect();
        lines.push(ProcessedLine {
            rich_text: String::new(),
            clean_text,
            spans,
            header_level: *level as i32,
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
        });
    }
}

/// Paragraph 블록을 `lines`에 추가 (AST-only).
pub fn paragraph_to_lines(block: &Block, lines: &mut Vec<ProcessedLine>) {
    if let BlockType::Paragraph { inline } = &block.kind {
        let line_groups = split_inline_by_lines(inline);
        for group in &line_groups {
            let span_data = inline_spans_to_span_data(group);
            let clean_text: String = group.iter().map(|s| s.text.as_str()).collect();
            lines.push(ProcessedLine {
                rich_text: String::new(),
                clean_text,
                spans: span_data,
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
            });
        }
        if line_groups.is_empty() {
            lines.push(empty_processed_line(""));
        }
    }
}
