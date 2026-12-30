//! CodeBlock (`[CD]`~`[/CD]`) 블록 렌더러.
//!
//! [`UIRenderer`](super::super::ui_renderer::UIRenderer)의 dispatch 함수에서 호출된다.

use crate::process_line::ProcessedLine;
use pgml::ast::{Block, BlockType};

/// CodeBlock 블록이 차지하는 raw_lines 라인 수.
///
/// Why: `[CD]` 여는 줄 + 본문 줄 + `[/CD]` 닫는 줄을 모두 점유한다. 종전 상수 1 은 잔여 줄을
///      "미배정 라인"으로 흘려 표시 높이·블록 경계를 어긋나게 했다 (ADR-S6F §3.4, F11).
pub fn code_raw_line_count(block: &Block) -> usize {
    if let BlockType::CodeBlock { code, .. } = &block.kind {
        let body = if code.is_empty() {
            0
        } else {
            code.lines().count()
        };
        2 + body
    } else {
        1
    }
}

/// CodeBlock 블록을 `ProcessedLine`으로 변환 (raw_lines-aware).
pub fn render_code_block(
    block: &Block,
    raw: &dyn Fn(usize) -> String,
    _count: usize,
    depth: u8,
) -> Vec<ProcessedLine> {
    if let BlockType::CodeBlock { code, .. } = &block.kind {
        // Why 언어 라벨을 code_content 에 넣지 않는가: 코드 뷰어(`PGMLCodeBlock`)는 content 를
        //   단일 모노스페이스 Text 로 그린다 — `[python]` 이 "코드 첫 줄"처럼 보여 실제 코드로
        //   오인된다(수동 검증: Mola_mola.pgml 코드 블록 1행이 `[python]`). 언어 지정은
        //   원문 `[CD python]` 줄에 그대로 남아 있고 그 줄을 편집할 때 보인다.
        let code_content = code.clone();
        let mut result = vec![ProcessedLine {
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
            // Why: 중첩 컨텍스트의 코드 블록도 깊이를 표시에 반영한다 (ADR-S6F §3.1-3, F3).
            indent_level: depth,
            is_unordered_list: false,
            is_ordered_list: false,
            ordered_list_index: 0,
            is_blockquote: false,
        }];

        // Why: 본문·닫기 태그 줄도 raw 1줄씩 점유한다. `is_code_content` 로 표식해 다른 분기가
        //      코드 본문을 텍스트로 중복 표시하지 않게 한다 (ADR-S6F §3.4, F11).
        let body_count = if code.is_empty() {
            0
        } else {
            code.lines().count()
        };
        for i in 0..(body_count + 1) {
            result.push(ProcessedLine {
                rich_text: String::new(),
                clean_text: raw(1 + i),
                spans: Vec::new(),
                header_level: 0,
                is_special: true,
                is_comment: false,
                is_table_content: false,
                is_table_start: false,
                is_code_block: false,
                is_code_start: false,
                is_code_content: true,
                is_hr: false,
                table_title: String::new(),
                table_rows: Vec::new(),
                code_content: String::new(),
                indent_level: depth,
                is_unordered_list: false,
                is_ordered_list: false,
                ordered_list_index: 0,
                is_blockquote: false,
            });
        }
        result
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
            indent_level: 0,
            is_unordered_list: false,
            is_ordered_list: false,
            ordered_list_index: 0,
            is_blockquote: false,
        }]
    }
}
