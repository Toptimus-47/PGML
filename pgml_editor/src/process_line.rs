//! `ProcessedLine` 구조체 — UI 렌더링을 위한 1:1 라인 표현.
//!
//! pgml 코어 크레이트의 [`pgml::span::SpanData`]와 [`pgml::span::CellData`]를 참조한다.

use pgml::span::{SpanData, CellData};

/// UI 렌더링 파이프라인의 최종 출력 단위.
///
/// 각 인스턴스는 PGML 소스의 한 줄(또는 블록의 가상 줄)에 대응한다.
/// 모든 bool 필드는 Slint 바인딩을 위해 `bool`로 유지한다.
#[derive(Debug, Clone)]
pub struct ProcessedLine {
    pub rich_text: String,
    pub clean_text: String,
    pub spans: Vec<SpanData>,
    pub header_level: i32,
    pub is_special: bool,
    pub is_comment: bool,
    pub is_table_content: bool,
    pub is_table_start: bool,
    pub is_code_block: bool,
    pub is_code_start: bool,
    pub is_code_content: bool,
    pub is_hr: bool,
    pub table_title: String,
    pub table_rows: Vec<Vec<CellData>>,
    pub code_content: String,
    pub is_unordered_list: bool,
    pub is_ordered_list: bool,
    pub ordered_list_index: i32,
    pub is_blockquote: bool,
    /// 중첩 깊이(0 = 최상위). **표시 전용 파생값**이며 `clean_text` 에는 들여쓰기를 주입하지 않는다.
    /// Why: raw 1:1 매핑(ADR-S5 §2.2-6)을 유지한 채 시각 들여쓰기만 전달하기 위한 채널 (ADR-S6 §2.2-4).
    pub indent_level: u8,
}
