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
    depth: u8,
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
        // Why: 중첩 인용/목록 안의 수평선도 깊이를 따른다 (ADR-S6F §3.1-3, F3).
        indent_level: depth,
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
///
/// # 현재 렌더 경로에서 도달하지 않는다 (D1=A 확정)
/// 각주 본문은 **참조 위치에 인라인**으로 표시된다
/// ([`crate::ui_renderer`] 의 `attach_footnote_bodies`). 이 함수는 각주 블록을 문서 끝
/// 라인으로 펼치는 "각주 섹션" 방식(B안)의 잔여 구현이며, 각주 블록의 `start_line` 이 0 이라
/// raw 1:1 매핑(`render_with_raw_lines`) 순회에서 호출되지 않는다.
/// Why 남겨 두는가: B안(문서 끝 섹션)으로 전환할 때 라벨·본문 조립 규칙을 다시 쓰지 않기 위해서다.
pub fn render_footnote_block(
    block: &Block,
    _raw: &dyn Fn(usize) -> String,
    _count: usize,
    depth: u8,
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
            // Why: 각주 줄도 중첩 깊이를 표시에 반영한다 (ADR-S6F §3.1-3, F3).
            indent_level: depth,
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

