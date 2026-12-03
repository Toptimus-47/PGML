//! List (unordered `- ` / ordered `#. `) 블록 렌더러.
//!
//! [`UIRenderer`](super::super::ui_renderer::UIRenderer)의 dispatch 함수에서 호출된다.

use pgml::ast::{Block, BlockType};
use crate::process_line::ProcessedLine;
use crate::ui_renderer::inline_spans_to_span_data;

/// List 블록이 차지하는 raw_lines 라인 수.
///
/// Why: 중첩 도입 후 항목 1개는 "본문 1줄 + 자식 블록 점유 줄 수"를 차지한다.
///      종전 `items.len()` 계산은 자식 줄을 누락해 raw 1:1 매핑을 깨뜨렸다 (ADR-S6 §2.2-2).
pub fn list_raw_line_count(block: &Block) -> usize {
    if let BlockType::List { items, .. } = &block.kind {
        items
            .iter()
            .map(|item| {
                1 + item
                    .children
                    .iter()
                    .skip(1)
                    .map(super::block_raw_line_count)
                    .sum::<usize>()
            })
            .sum::<usize>()
            .max(1)
    } else {
        1
    }
}

/// List 블록을 `ProcessedLine` 목록으로 변환 (raw_lines-aware, DFS 평탄화).
///
/// Why: 자식 블록은 별도 줄로 렌더해야 하며(자식 폐기 금지), 생성 순서가 원문 줄 순서와
///      일치해야 줄번호·캐럿 매핑이 유지된다 (ADR-S6 §2.2-3, §2.2-5).
pub fn render_list_block(
    block: &Block,
    raw: &dyn Fn(usize) -> String,
    _count: usize,
    depth: u8,
) -> Vec<ProcessedLine> {
    if let BlockType::List { ordered, items } = &block.kind {
        let mut result: Vec<ProcessedLine> = Vec::new();
        let mut offset = 0usize;

        for (i, item) in items.iter().enumerate() {
            // Why: 본문은 항상 첫 자식 Paragraph 다 — 모든 Paragraph 를 병합하면 자식 텍스트가 중복된다.
            let body_inline = item
                .children
                .first()
                .and_then(|c| match &c.kind {
                    BlockType::Paragraph { inline } => Some(inline.clone()),
                    _ => None,
                })
                .unwrap_or_default();

            let spans = inline_spans_to_span_data(&body_inline);
            let clean_text: String = body_inline.iter().map(|s| s.text.as_str()).collect();
            result.push(ProcessedLine {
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
                indent_level: depth,
            });
            offset += 1;

            for child in item.children.iter().skip(1) {
                let child_count = super::block_raw_line_count(child);
                let child_raw = |o: usize| -> String { raw(offset + o) };
                result.extend(super::render_block_with_raw(
                    child,
                    &child_raw,
                    child_count,
                    depth + 1,
                ));
                offset += child_count;
            }
        }
        result
    } else {
        Vec::new()
    }
}

