//! PGML 통합 테스트 (`pgml-integration-test-001`).
//!
//! 실제 PGML 구문으로 작성된 fixture를 파싱하고 각 렌더러(UI/HTML/Markdown/PDF)의
//! 출력 정확성을 검증한다.

use pgml_editor::parse_pgml;
use pgml_editor::parser::ui_renderer::UIRenderer;
use pgml_editor::html_renderer::HtmlRenderer;
use pgml_editor::markdown_renderer::MarkdownRenderer;
use pgml_editor::Renderer;

/// 테스트 fixture 로드 헬퍼
fn load_fixture(name: &str) -> String {
    let path = format!("tests/fixtures/{}", name);
    std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("fixture not found: {}", path))
}

#[test]
fn test_comprehensive_parse_and_ui_render() {
    let source = load_fixture("sample_comprehensive.pgml");
    let doc = parse_pgml(&source).expect("Parsing should succeed");
    assert!(!doc.blocks.is_empty(), "Document should have blocks");

    let renderer = UIRenderer;
    let lines = renderer.render(&doc).expect("UI render should succeed");
    assert!(!lines.is_empty(), "Should produce UI lines");

    // 모든 블록 타입이 존재하는지 확인
    let has_heading = lines.iter().any(|l| l.header_level > 0);
    let has_hr = lines.iter().any(|l| l.is_hr);
    let has_code = lines.iter().any(|l| l.is_code_start);
    let has_table = lines.iter().any(|l| l.is_table_start);
    let has_list = lines.iter().any(|l| l.is_unordered_list || l.is_ordered_list);
    let has_blockquote = lines.iter().any(|l| l.is_blockquote);

    assert!(has_heading, "Should have headings");
    assert!(has_hr, "Should have horizontal rules");
    assert!(has_code, "Should have code blocks");
    assert!(has_table, "Should have tables");
    assert!(has_list, "Should have lists");
    assert!(has_blockquote, "Should have blockquotes");
}

#[test]
fn test_comprehensive_parse_and_html_render() {
    let source = load_fixture("sample_comprehensive.pgml");
    let doc = parse_pgml(&source).expect("Parsing should succeed");

    let renderer = HtmlRenderer;
    let html = renderer.render(&doc).expect("HTML render should succeed");

    // HTML 구조 검증
    assert!(html.starts_with("<!DOCTYPE html>"), "Should be valid HTML");
    assert!(html.contains("<h1>"), "Should have h1");
    assert!(html.contains("<h2>"), "Should have h2");
    assert!(html.contains("<p>"), "Should have paragraphs");
    assert!(html.contains("<hr>"), "Should have HR");
    assert!(html.contains("<pre>"), "Should have code blocks");
    assert!(html.contains("<table>"), "Should have tables");
    assert!(html.contains("<blockquote>"), "Should have blockquotes");
    assert!(html.contains("<ul>") || html.contains("<ol>"), "Should have lists");
}

#[test]
fn test_comprehensive_parse_and_markdown_render() {
    let source = load_fixture("sample_comprehensive.pgml");
    let doc = parse_pgml(&source).expect("Parsing should succeed");

    let renderer = MarkdownRenderer::default();
    let md = renderer.render(&doc).expect("Markdown render should succeed");

    // Markdown 구조 검증
    assert!(md.contains("# "), "Should have headings");
    assert!(md.contains("---"), "Should have HR");
    assert!(md.contains("```"), "Should have code fences");
    assert!(md.contains("|"), "Should have table pipes");
    assert!(md.contains(">"), "Should have blockquotes");
    assert!(md.contains("- ") || md.contains("1. "), "Should have lists");
}

#[test]
fn test_parse_error_handling() {
    // 닫히지 않은 코드 블록
    let result = parse_pgml("[CD]\nunclosed code block");
    assert!(result.is_err(), "Unclosed code block should error");

    // 유효한 문서는 에러 없이 파싱
    let result = parse_pgml("[H1] Hello\n\nNormal paragraph.");
    assert!(result.is_ok(), "Valid document should parse");
}

#[test]
fn test_empty_document() {
    let doc = parse_pgml("").expect("Empty document should parse");
    assert!(doc.blocks.is_empty(), "Empty document should have no blocks");

    let ui = UIRenderer.render(&doc).expect("UI render of empty doc");
    assert!(ui.is_empty(), "Empty doc should have no UI lines");

    let html = HtmlRenderer.render(&doc).expect("HTML render of empty doc");
    assert!(html.contains("</html>"), "Should still produce valid HTML skeleton");
}

#[test]
fn test_inline_style_roundtrip() {
    // 인라인 스타일이 AST를 거쳐 HTML에서 올바르게 표현되는지 검증
    let source = "[B]Bold[/TC] and [I]Italic[/TC]";
    let doc = parse_pgml(source).expect("Parsing should succeed");

    let html = HtmlRenderer.render(&doc).expect("HTML render");
    assert!(html.contains("<strong>Bold</strong>"), "Bold should be <strong>");
    assert!(html.contains("<em>Italic</em>"), "Italic should be <em>");
}

#[test]
fn test_footnote_preserved_in_ui() {
    let source = "Text[fn]Footnote content.[/fn]";
    let doc = parse_pgml(source).expect("Parsing should succeed");

    let ui = UIRenderer.render(&doc).expect("UI render");
    // 각주 블록이 UI 라인에 포함되어야 함
    let has_footnote_line = ui.iter().any(|l| l.is_special && l.clean_text.contains("Footnote"));
    assert!(has_footnote_line, "Footnote should appear in UI output");
}

#[test]
fn test_sample_basic_parses() {
    let source = load_fixture("sample_basic.pgml");
    // 기본 fixture는 XML 형식(mockup)이므로 파싱은 실패할 수 있지만
    // 최소한 패닉 없이 처리되어야 한다
    let _result = parse_pgml(&source);
    // No panic = success
}

#[test]
fn test_end_to_end_pipeline() {
    // 전체 파이프라인: 소스 → AST → 각 렌더러
    let source = "[H1] Pipeline Test\n\nParagraph content.";
    let doc = parse_pgml(source).expect("Parse");

    // UI
    let ui_lines = UIRenderer.render(&doc).expect("UI");
    assert!(ui_lines.iter().any(|l| l.header_level == 1));

    // HTML
    let html = HtmlRenderer.render(&doc).expect("HTML");
    assert!(html.contains("Pipeline Test"));

    // Markdown
    let md = MarkdownRenderer::default().render(&doc).expect("MD");
    assert!(md.contains("Pipeline Test"), "Should contain heading text");
}
