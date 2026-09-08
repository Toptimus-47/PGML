 //! PGML (Paged Markup Language) 코어 파서 라이브러리.
//!
//! # 공개 API
//!
//! - [`parse_pgml()`] — PGML 소스 문자열을 AST [`Document`]로 파싱
//! - [`parse_pgml_with_title()`] — 제목을 명시적으로 지정하여 파싱
//! - [`Renderer`] 트레이트 — AST → 출력 포맷 변환을 위한 공통 인터페이스
//!
//! # 모듈 구조
//!
//! - [`ast`] — 추상 구문 트리 (AST) 데이터 구조
//! - [`lexer`] — PGML 소스 → Token 스트림 변환
//! - [`parser`] — Token 스트림 → AST 변환
//! - [`span`] — 공유 데이터 구조체 (`SpanData`, `CellData`)
//! - [`error`] — 에러 타입 (`ParseError`, `RenderError`)
//! - [`renderer`] — 렌더러 공개 API re-export 허브

pub mod ast;
pub mod lexer;
pub mod parser;
pub mod span;
pub mod error;
pub mod renderer;

use crate::ast::Document;
use crate::lexer::Lexer;
use crate::error::{ParseError, RenderError};

/// PGML 소스 문자열을 AST [`Document`]로 파싱한다.
///
/// 문서 제목은 소스 첫 줄의 `[H1]` 헤더에서 추출하며, 없으면 빈 문자열로 설정된다.
///
/// # Errors
///
/// 파싱 중 오류가 발생하면 [`ParseError`]를 반환한다.
pub fn parse_pgml(source: &str) -> Result<Document, ParseError> {
    let title = extract_title(source);
    parse_pgml_with_title(source, &title)
}

/// PGML 소스 문자열을 지정된 제목과 함께 AST [`Document`]로 파싱한다.
///
/// [`parse_pgml()`]과 달리 제목을 외부에서 명시적으로 지정한다.
///
/// # Errors
///
/// 파싱 중 오류가 발생하면 [`ParseError`]를 반환한다.
pub fn parse_pgml_with_title(source: &str, title: &str) -> Result<Document, ParseError> {
    let tokens = Lexer::new(source).tokenize();
    crate::parser::parse(tokens, title)
}

/// 소스 첫 줄의 `[H1]` 헤더에서 제목을 추출한다.
fn extract_title(source: &str) -> String {
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("[H1]") {
            return rest.trim().to_string();
        }
    }
    String::new()
}

/// AST(`Document`)를 출력 포맷으로 변환하는 공통 렌더러 트레이트.
pub trait Renderer {
    /// 렌더러가 생성하는 출력 타입.
    type Output;

    /// AST 문서를 출력 포맷으로 변환한다.
    ///
    /// # Errors
    ///
    /// 렌더링 중 지원하지 않는 요소나 I/O 오류가 발생하면 [`RenderError`]를 반환한다.
    fn render(&self, doc: &Document) -> Result<Self::Output, RenderError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_pgml_returns_document() {
        let source = "[H1] Hello World\n\n간단한 문단입니다.";
        let doc = parse_pgml(source).expect("parse should succeed");
        assert_eq!(doc.metadata.title, "Hello World");
        assert!(doc.blocks.len() >= 2);
    }

    #[test]
    fn test_parse_pgml_with_title_overrides_h1() {
        let source = "[H1] Ignored Title\n\n내용";
        let doc = parse_pgml_with_title(source, "Override").expect("parse should succeed");
        assert_eq!(doc.metadata.title, "Override");
    }

    #[test]
    fn test_parse_pgml_empty_source() {
        let doc = parse_pgml("").expect("empty source should parse");
        assert!(doc.blocks.is_empty());
    }

    #[test]
    fn test_parse_pgml_error_propagation() {
        let result = parse_pgml("[CD]\ncode without close");
        assert!(result.is_err());
    }

    #[test]
    fn test_extract_title_from_h1() {
        assert_eq!(extract_title("[H1] My Title"), "My Title");
        assert_eq!(extract_title("[H1]My Title"), "My Title");
        assert_eq!(extract_title("[H1]  "), "");
        assert_eq!(extract_title("No header here"), "");
    }

    #[test]
    fn test_renderer_trait_bounds() {
        fn _takes_renderer<R: Renderer>(r: &R, doc: &Document) -> Result<R::Output, RenderError> {
            r.render(doc)
        }
        let _ = |_r: &(), _doc: &Document| -> Result<(), RenderError> { Ok(()) };
    }
}
