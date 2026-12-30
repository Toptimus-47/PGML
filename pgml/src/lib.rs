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
//! - [`serialize`] — AST → PGML 정본 표기 직렬화 (ADR-S7 §2.1)
//! - [`format`] — 원문 라인 포맷 정규화, 표기 보존 (ADR-S7 §2.4)

pub mod ast;
pub mod error;
pub mod format;
pub mod lexer;
pub mod parser;
pub mod renderer;
pub mod serialize;
pub mod span;

use crate::ast::Document;
use crate::error::{ParseError, RenderError};
use crate::lexer::Lexer;

/// PGML 소스 문자열을 AST [`Document`]로 파싱한다.
///
/// 문서 제목은 소스 첫 줄의 `[H1]` 헤더에서 추출하며, 없으면 빈 문자열로 설정된다.
///
/// # Errors
///
/// 파싱 중 오류가 발생하면 [`ParseError`]를 반환한다.
pub fn parse_pgml(source: &str) -> Result<Document, ParseError> {
    // Why: 제목도 문법과 동일한 규칙(대소문자 무시·선행 공백 허용)으로 판정해야 한다.
    //      종전 문자열 추출기는 대문자 `[H1]` 만 검사해 `[h1]` 문서의 제목을 잃었다 (L2-5).
    let mut doc = parse_pgml_with_title(source, "")?;
    doc.metadata.title = first_heading_title(&doc);
    Ok(doc)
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

/// 파싱 결과의 첫 `Heading { level: 1 }` 블록 텍스트를 문서 제목으로 사용한다.
///
/// Why: 렉서가 대소문자·선행 공백을 이미 정규화하므로, 제목 추출이 파서 결과를 재사용하면
///      문법과 자동으로 일치한다(문자열 규칙 이중 구현 제거). 라인 중간의 `[H1]` 은
///      리터럴 텍스트이므로 후보가 될 수 없다 (§1.1 G1, L2-5).
fn first_heading_title(doc: &Document) -> String {
    doc.blocks
        .iter()
        .find_map(|block| match &block.kind {
            crate::ast::BlockType::Heading { level: 1, inline } => Some(
                inline
                    .iter()
                    .map(|span| span.text.as_str())
                    .collect::<String>()
                    .trim()
                    .to_string(),
            ),
            _ => None,
        })
        .unwrap_or_default()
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
        // 제목 추출은 파서 결과(AST)를 재사용한다 — 문법과 동일 규칙 (L2-5).
        assert_eq!(
            parse_pgml("[H1] My Title").unwrap().metadata.title,
            "My Title"
        );
        assert_eq!(
            parse_pgml("[H1]My Title").unwrap().metadata.title,
            "My Title"
        );
        assert_eq!(parse_pgml("[H1]  ").unwrap().metadata.title, "");
        assert_eq!(parse_pgml("No header here").unwrap().metadata.title, "");
    }

    #[test]
    fn l2_5_title_from_lowercase_h1_block() {
        // Why: §1.1 은 태그 이름의 ASCII 대소문자를 구분하지 않고, API.md 는 첫 [H1] 헤더에서
        //      제목을 추출한다고 규정한다. 종전 추출기는 대문자 [H1] 문자열만 검사해 제목을 잃었다.
        let doc = parse_pgml("[h1] 소문자 헤더\n\n본문").expect("parse should succeed");
        assert_eq!(doc.metadata.title, "소문자 헤더");
    }

    #[test]
    fn l2_5_title_ignores_inline_h1_text() {
        // 라인 중간 [H1] 은 리터럴 텍스트이므로 제목 근거가 되지 않는다 (§1.1 G1).
        let doc = parse_pgml("본문 [H1] 은 리터럴").expect("parse should succeed");
        assert_eq!(doc.metadata.title, "");
    }

    #[test]
    fn test_renderer_trait_bounds() {
        fn _takes_renderer<R: Renderer>(r: &R, doc: &Document) -> Result<R::Output, RenderError> {
            r.render(doc)
        }
        let _ = |_r: &(), _doc: &Document| -> Result<(), RenderError> { Ok(()) };
    }
}
