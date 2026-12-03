//! BlockQuote (`[BQ]`~`[/BQ]`) 블록 렌더러.
//!
//! children 블록의 재귀 렌더링을 위해 [`super::render_block_with_raw`]를 호출한다.
//! [`UIRenderer`](super::super::ui_renderer::UIRenderer)의 dispatch 함수에서 호출된다.

use pgml::ast::{Block, BlockType};
use crate::process_line::ProcessedLine;
use crate::ui_renderer::empty_processed_line;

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
    depth: u8,
) -> Vec<ProcessedLine> {
    if let BlockType::BlockQuote { children } = &block.kind {
        let mut result = Vec::new();
        let mut child_offset = 0;
        // Why: 인용문 자식은 한 단계 깊게 렌더해 시각 들여쓰기를 만든다 (ADR-S6 §2.2-4).
        let child_depth = depth + 1;
        for child in children {
            let child_count = super::block_raw_line_count(child);
            let child_raw = |offset: usize| -> String {
                raw(child_offset + offset)
            };
            let child_lines = super::render_block_with_raw(child, &child_raw, child_count, child_depth);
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

