//! PGML 직렬화(쓰기) 계층 — Sprint 7 `S7-2a` / ADR-S7 §2.1·§2.2.
//!
//! # 역할 분리(계약)
//!
//! - **직렬화기**(본 모듈): AST/뷰모델 → **정본 표기** PGML 생성. 구조 왕복만 책임진다.
//! - **포맷터**(`pgml::format`, S7-3): 원문 라인을 **표기 보존**한 채 정규화. 표기 보존은 이쪽 책임이다.
//!
//! Why: AST 는 표기 정보(표 별칭·제목 구분자·셀 구분자 원표기 등)를 보존하지 않는다.
//! 두 계약을 한 경로로 합치면 "포맷 1회로 표기가 바뀌는" 회귀가 발생한다.
//!
//! 오류는 **타입화된 열거형**만 반환한다. 사용자향 한국어 문구 생성은 표면(에디터) 계층의 책임이다.

pub mod document;
pub mod table;

pub use document::{serialize_document, serialize_document_lines, structural_eq};
pub use table::{
    DelimiterKind, TableNotation, TableTag, escape_cell, serialize_table,
    serialize_table_from_rendered,
};

/// 직렬화 실패 — 표면 계층이 문구로 변환한다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SerializeError {
    /// 셀 본문에 열 구분자(탭/연속 공백 4개)가 포함되어 저장할 수 없다 (ADR-004 `G2`·`D5`).
    CellContainsDelimiter {
        /// 0-based 행 인덱스.
        row: usize,
        /// 0-based 열 인덱스.
        col: usize,
        kind: DelimiterKind,
    },
}

impl std::fmt::Display for SerializeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SerializeError::CellContainsDelimiter { row, col, kind } => write!(
                f,
                "cell contains column delimiter: row={}, col={}, kind={:?}",
                row + 1,
                col + 1,
                kind
            ),
        }
    }
}

impl std::error::Error for SerializeError {}
