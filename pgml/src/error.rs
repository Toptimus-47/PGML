//! PGML 에러 타입 정의 (`pgml-arch-refactor-002`).
//!
//! `ParseError`는 Token 스트림 → `Document`(AST) 변환 단계(`pgml-arch-refactor-003`의 Parser)에서
//! 사용하고, `RenderError`는 AST → 각 출력 포맷(UI/PDF/HTML/Markdown) 렌더러들이 공통으로 사용한다.
//! 두 타입 모두 `thiserror`로 구현하며, 최종 사용자에게 그대로 노출해도 무방한
//! 한국어 메시지를 제공한다(내부 개발 로그/주석은 기술 영어 유지).

use crate::ast::SourceSpan;
use thiserror::Error;

/// PGML 소스를 AST로 파싱하는 과정에서 발생할 수 있는 에러.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum ParseError {
    /// 여는 태그에 대응하는 닫는 태그가 끝까지 발견되지 않은 경우.
    /// 예: `[CD]`, `[fn]`, `[TL]` 등이 파일 끝까지 닫히지 않음.
    #[error("{start_line}번째 줄에서 시작된 '[{tag}]' 태그가 닫히지 않았습니다. '[/{tag}]'를 추가해주세요.")]
    UnclosedTag { tag: String, start_line: u32 },

    /// 닫는 태그가 현재 열려 있는 태그와 일치하지 않는 경우.
    /// 예: `[B]`가 열려 있는데 `[/I]`로 닫으려는 경우.
    #[error("{line}번째 줄: '[/{found}]' 태그를 찾았지만, 현재 닫아야 할 태그는 '[/{expected}]'입니다.")]
    MismatchedCloseTag { expected: String, found: String, line: u32 },

    /// 헤더 레벨이 1~6 범위를 벗어난 경우.
    #[error("{line}번째 줄: 헤더 레벨은 1~6 사이여야 하지만 {level}입니다.")]
    InvalidHeaderLevel { level: u8, line: u32 },

    /// 색상 태그(`RGB`/`HEX`/사전 지정 색상명)의 값이 올바르지 않은 경우.
    #[error("{line}번째 줄: 색상 값 '{value}'을(를) 해석할 수 없습니다.")]
    InvalidColorValue { value: String, line: u32 },

    /// 표(`[TL]`/`[TB]`/`[TBL]`) 구조가 올바르지 않은 경우 (예: 행마다 열 개수 불일치).
    #[error("{line}번째 줄: 표 구조에 문제가 있습니다 — {reason}")]
    MalformedTable { reason: String, line: u32 },

    /// 예상한 토큰과 실제로 발견된 토큰이 다른 경우 (일반적인 파싱 오류).
    #[error("{line}번째 줄: '{expected}'가 필요하지만 '{found}'을(를) 발견했습니다.")]
    UnexpectedToken { expected: String, found: String, line: u32 },

    /// 문서가 예기치 않게 끝난 경우 (예: 닫히지 않은 블록이 있는 상태에서 EOF 도달).
    #[error("문서가 예기치 않게 끝났습니다: {context}")]
    UnexpectedEof { context: String },
}

impl ParseError {
    /// 이 에러가 발생한 소스 위치를 `SourceSpan`으로 변환한다.
    /// 정확한 종료 위치를 알 수 없는 경우 시작 위치와 동일하게 채운다.
    pub fn span(&self) -> SourceSpan {
        let line = match self {
            ParseError::UnclosedTag { start_line, .. } => *start_line,
            ParseError::MismatchedCloseTag { line, .. } => *line,
            ParseError::InvalidHeaderLevel { line, .. } => *line,
            ParseError::InvalidColorValue { line, .. } => *line,
            ParseError::MalformedTable { line, .. } => *line,
            ParseError::UnexpectedToken { line, .. } => *line,
            ParseError::UnexpectedEof { .. } => 0,
        };
        SourceSpan { start_line: line, start_col: 0, end_line: line, end_col: 0 }
    }
}

/// AST를 각 출력 포맷(UI 미리보기/PDF/HTML/Markdown)으로 렌더링하는 과정에서 발생할 수 있는 에러.
#[derive(Debug, Error)]
pub enum RenderError {
    /// 특정 렌더러가 지원하지 않는 블록/인라인 요소를 만난 경우
    /// (예: Markdown 렌더러가 표현할 수 없는 색상 태그).
    #[error("{renderer} 렌더러는 '{element}' 요소를 지원하지 않습니다.")]
    UnsupportedElement { renderer: String, element: String },

    /// 표 구조가 렌더링하기에 유효하지 않은 경우 (예: 행마다 열 개수 불일치).
    #[error("표 구조가 올바르지 않아 렌더링할 수 없습니다: {reason}")]
    InvalidTableStructure { reason: String },

    /// 폰트 파일을 찾거나 읽어올 수 없는 경우 (PDF 내보내기 등).
    #[error("폰트 파일 '{path}'을(를) 불러올 수 없습니다: {reason}")]
    FontLoadFailed { path: String, reason: String },

    /// 파일 시스템 입출력 에러 (내보내기 저장 실패 등).
    #[error("파일 입출력 중 오류가 발생했습니다: {0}")]
    Io(#[from] std::io::Error),

    /// 위 항목으로 분류되지 않는 기타 렌더링 에러.
    #[error("렌더링 중 오류가 발생했습니다: {0}")]
    Other(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unclosed_tag_message_is_user_friendly() {
        let err = ParseError::UnclosedTag { tag: "CD".to_string(), start_line: 3 };
        let msg = err.to_string();
        assert!(msg.contains("3번째 줄"));
        assert!(msg.contains("[CD]"));
        assert!(msg.contains("[/CD]"));
    }

    #[test]
    fn test_mismatched_close_tag_message() {
        let err = ParseError::MismatchedCloseTag {
            expected: "B".to_string(),
            found: "I".to_string(),
            line: 5,
        };
        let msg = err.to_string();
        assert!(msg.contains("[/I]"));
        assert!(msg.contains("[/B]"));
    }

    #[test]
    fn test_invalid_header_level_message() {
        let err = ParseError::InvalidHeaderLevel { level: 9, line: 1 };
        assert_eq!(
            err.to_string(),
            "1번째 줄: 헤더 레벨은 1~6 사이여야 하지만 9입니다."
        );
    }

    #[test]
    fn test_parse_error_span_maps_to_source_span() {
        let err = ParseError::InvalidColorValue { value: "#ZZZZZZ".to_string(), line: 7 };
        let span = err.span();
        assert_eq!(span.start_line, 7);
        assert_eq!(span.end_line, 7);
    }

    #[test]
    fn test_unexpected_eof_span_defaults_to_zero() {
        let err = ParseError::UnexpectedEof { context: "표가 닫히지 않음".to_string() };
        assert_eq!(err.span().start_line, 0);
    }

    #[test]
    fn test_render_error_unsupported_element_message() {
        let err = RenderError::UnsupportedElement {
            renderer: "Markdown".to_string(),
            element: "표".to_string(),
        };
        assert!(err.to_string().contains("Markdown"));
        assert!(err.to_string().contains("표"));
    }

    #[test]
    fn test_render_error_io_conversion() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file missing");
        let err: RenderError = io_err.into();
        assert!(matches!(err, RenderError::Io(_)));
        assert!(err.to_string().contains("파일 입출력"));
    }
}
