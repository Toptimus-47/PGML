//! Table (`[TBL]`~`[/TBL]`) 블록 렌더러.
//!
//! [`UIRenderer`](super::super::ui_renderer::UIRenderer)의 dispatch 함수에서 호출된다.

use pgml::ast::{Block, BlockType, TableCell};
use pgml::renderer::CellData;
use crate::process_line::ProcessedLine;
use crate::ui_renderer::inline_spans_to_span_data;

/// Table 블록이 차지하는 raw_lines 라인 수.
pub fn table_raw_line_count(block: &Block) -> usize {
    if let BlockType::Table { rows, .. } = &block.kind {
        2 + rows.len()
    } else {
        1
    }
}

/// Table 블록을 `ProcessedLine` 목록으로 변환 (raw_lines-aware).
pub fn render_table_block(
    block: &Block,
    raw: &dyn Fn(usize) -> String,
    _count: usize,
) -> Vec<ProcessedLine> {
    if let BlockType::Table { name, rows } = &block.kind {
        let table_rows: Vec<Vec<CellData>> = rows
            .iter()
            .map(|r| r.cells.iter().map(collect_cell_spans).collect())
            .collect();

        let mut result = Vec::new();

        // [TL] / [TBL] 라인
        result.push(ProcessedLine {
            rich_text: String::new(),
            clean_text: raw(0),
            spans: Vec::new(),
            header_level: 0,
            is_special: true,
            is_comment: false,
            is_table_content: false,
            is_table_start: true,
            is_code_block: false,
            is_code_start: false,
            is_code_content: false,
            is_hr: false,
            table_title: name.clone().unwrap_or_default(),
            table_rows: table_rows.clone(),
            code_content: String::new(),
            is_unordered_list: false,
            is_ordered_list: false,
            ordered_list_index: 0,
            is_blockquote: false,
        });

        // 데이터 행 (각 행 = 1 ProcessedLine, is_table_content = true)
        for (i, _row) in table_rows.iter().enumerate() {
            result.push(ProcessedLine {
                rich_text: String::new(),
                clean_text: raw(i + 1),
                spans: Vec::new(),
                header_level: 0,
                is_special: true,
                is_comment: false,
                is_table_content: true,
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

        // [/TBL] 종료 마커
        result.push(ProcessedLine {
            rich_text: String::new(),
            clean_text: raw(1 + rows.len()),
            spans: Vec::new(),
            header_level: 0,
            is_special: true,
            is_comment: false,
            is_table_content: true,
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

        result
    } else {
        Vec::new()
    }
}

/// Table 블록을 `lines`에 추가 (AST-only).
pub fn table_block_to_lines(block: &Block, lines: &mut Vec<ProcessedLine>) {
    if let BlockType::Table { name, rows } = &block.kind {
        let table_rows: Vec<Vec<CellData>> = rows
            .iter()
            .map(|r| r.cells.iter().map(collect_cell_spans).collect())
            .collect();

        lines.push(ProcessedLine {
            rich_text: String::new(),
            clean_text: String::new(),
            spans: Vec::new(),
            header_level: 0,
            is_special: true,
            is_comment: false,
            is_table_content: false,
            is_table_start: true,
            is_code_block: false,
            is_code_start: false,
            is_code_content: false,
            is_hr: false,
            table_title: name.clone().unwrap_or_default(),
            table_rows: table_rows.clone(),
            code_content: String::new(),
            is_unordered_list: false,
            is_ordered_list: false,
            ordered_list_index: 0,
            is_blockquote: false,
        });

        for row in &table_rows {
            let row_text: String = row.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join("\t");
            lines.push(ProcessedLine {
                rich_text: String::new(),
                clean_text: row_text,
                spans: Vec::new(),
                header_level: 0,
                is_special: true,
                is_comment: false,
                is_table_content: true,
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

        lines.push(ProcessedLine {
            rich_text: String::new(),
            clean_text: "[/TBL]".to_string(),
            spans: Vec::new(),
            header_level: 0,
            is_special: true,
            is_comment: false,
            is_table_content: true,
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

/// TableCell의 텍스트와 인라인 스타일(spans) 정보를 함께 수집한다.
pub fn collect_cell_spans(cell: &TableCell) -> CellData {
    let inline = &cell.inline;
    let text: String = inline.iter().map(|s| s.text.as_str()).collect();
    let spans = inline_spans_to_span_data(inline);
    CellData { text, spans }
}
