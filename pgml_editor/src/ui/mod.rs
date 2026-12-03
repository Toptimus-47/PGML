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
///
/// `depth` 는 이 블록의 트리 깊이(최상위 = 0)이며, 생성되는 `ProcessedLine.indent_level` 의 근거다.
/// Why: AST 에 깊이 필드를 두지 않고(SSOT 이원화 방지) 렌더 시 중첩 구조에서 파생시킨다 (ADR-S6 §2.2-4).
pub fn render_block_with_raw(
    block: &Block,
    raw: &dyn Fn(usize) -> String,
    count: usize,
    depth: u8,
) -> Vec<ProcessedLine> {
    match &block.kind {
        BlockType::Heading { .. } => heading::render_heading_block(block, raw, count, depth),
        BlockType::Paragraph { .. } => heading::render_paragraph_block(block, raw, count, depth),
        BlockType::CodeBlock { .. } => code::render_code_block(block, raw, count, depth),
        BlockType::BlockQuote { .. } => quote::render_quote_block(block, raw, count, depth),
        BlockType::List { .. } => list::render_list_block(block, raw, count, depth),
        BlockType::Table { .. } => table::render_table_block(block, raw, count, depth),
        BlockType::HorizontalRule => misc::render_hr_block(block, raw, count, depth),
        BlockType::Footnote { .. } => misc::render_footnote_block(block, raw, count, depth),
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
