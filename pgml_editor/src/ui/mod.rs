//! 블록 타입별 UI 렌더러 모듈 모음.
//!
//! 각 모듈은 [`BlockType`](pgml::ast::BlockType)의 특정 variant에 대한
//! 렌더링 로직을 담당한다. [`UIRenderer`](super::ui_renderer::UIRenderer)는 이 모듈들의
//! 함수를 호출하여 AST를 [`ProcessedLine`](super::renderer::ProcessedLine)으로 변환한다.

pub mod heading;
pub mod table;
pub mod list;
pub mod code;
pub mod quote;
pub mod misc;

use pgml::ast::{Block, BlockType};
use crate::process_line::ProcessedLine;

/// BlockType에 따라 적절한 블록 렌더러로 dispatch한다.
/// (raw_lines-aware variant — render_with_raw_lines()에서 사용)
pub fn render_block_with_raw(
    block: &Block,
    raw: &dyn Fn(usize) -> String,
    count: usize,
) -> Vec<ProcessedLine> {
    match &block.kind {
        BlockType::Heading { .. } => heading::render_heading_block(block, raw, count),
        BlockType::Paragraph { .. } => heading::render_paragraph_block(block, raw, count),
        BlockType::CodeBlock { .. } => code::render_code_block(block, raw, count),
        BlockType::BlockQuote { .. } => quote::render_quote_block(block, raw, count),
        BlockType::List { .. } => list::render_list_block(block, raw, count),
        BlockType::Table { .. } => table::render_table_block(block, raw, count),
        BlockType::HorizontalRule => misc::render_hr_block(block, raw, count),
        BlockType::Footnote { .. } => misc::render_footnote_block(block, raw, count),
    }
}

/// BlockType에 따라 블록이 차지하는 raw_lines 라인 수를 반환한다.
pub fn block_raw_line_count(block: &Block) -> usize {
    match &block.kind {
        BlockType::Heading { .. } => heading::heading_raw_line_count(block),
        BlockType::Paragraph { .. } => heading::paragraph_raw_line_count(block),
        BlockType::CodeBlock { .. } => code::code_raw_line_count(block),
        BlockType::BlockQuote { .. } => quote::quote_raw_line_count(block),
        BlockType::List { .. } => list::list_raw_line_count(block),
        BlockType::Table { .. } => table::table_raw_line_count(block),
        BlockType::HorizontalRule => misc::hr_raw_line_count(block),
        BlockType::Footnote { .. } => misc::footnote_raw_line_count(block),
    }
}

/// BlockType에 따라 AST-only 블록 → ProcessedLine 변환을 dispatch한다.
/// (Renderer trait impl의 block_to_lines()에서 사용)
pub fn block_to_lines(block: &Block, lines: &mut Vec<ProcessedLine>) {
    match &block.kind {
        BlockType::Heading { .. } => heading::heading_to_lines(block, lines),
        BlockType::Paragraph { .. } => heading::paragraph_to_lines(block, lines),
        BlockType::CodeBlock { .. } => code::code_block_to_lines(block, lines),
        BlockType::BlockQuote { .. } => quote::quote_block_to_lines(block, lines),
        BlockType::List { .. } => list::list_block_to_lines(block, lines),
        BlockType::Table { .. } => table::table_block_to_lines(block, lines),
        BlockType::HorizontalRule => misc::hr_block_to_lines(block, lines),
        BlockType::Footnote { .. } => misc::footnote_block_to_lines(block, lines),
    }
}
