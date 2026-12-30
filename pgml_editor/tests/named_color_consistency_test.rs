//! 명명색 3경로 일치 — UI(`editor_adapter`)·PDF(`pdf_renderer`)·HTML(CSS 위임).
//!
//! # 고정 대상
//! 1. 같은 이름이 UI·PDF 에서 같은 RGB 로 내려온다 — 코어 표 `pgml::span::named_color` 단일 출처.
//! 2. 값은 CSS 명명색과 일치한다 — HTML 출력은 CSS 에 위임하므로 값이 다르면 경로가 갈린다
//!    (종전 UI 만 `green` 을 (0,255,0) 으로 들고 있었다).
//! 3. 미지원 이름은 UI 에서 검정 폴백(패닉 없음).
//!
//! # 왜 원문 스캔을 함께 쓰는가
//! 색 값 일치는 동작 테스트로 확인되지만 "각 경로가 자기 표를 다시 들고 있지 않다"는 구조 계약은
//! GUI·PDF 렌더 없이는 관측되지 않는다. 표 복제는 조용히 되살아나는 종류의 회귀다.

use pgml::Renderer;
use pgml::renderer::named_color;
use pgml_editor::editor_adapter::document_to_line_model;
use pgml_editor::html_renderer::HtmlRenderer;
use slint::Model;

const PDF_RENDERER: &str = include_str!("../src/pdf_renderer.rs");
const EDITOR_ADAPTER_SRC: &str = include_str!("../src/editor_adapter.rs");

#[test]
fn named_color_table_matches_css_values() {
    // CSS 기본 16색 — 값이 CSS 와 다르면 HTML 경로와 갈린다.
    assert_eq!(named_color("black"), Some((0, 0, 0)));
    assert_eq!(
        named_color("green"),
        Some((0, 128, 0)),
        "CSS green 은 (0,128,0) — 종전 UI 만 (0,255,0) 로 HTML·PDF 와 달랐다"
    );
    assert_eq!(named_color("lime"), Some((0, 255, 0)));
    assert_eq!(named_color("orange"), Some((255, 165, 0)));
    assert_eq!(named_color("teal"), Some((0, 128, 128)));
    // 대소문자·공백 무시 (§2.6 ADR-004 G8: 소문자 정규화)
    assert_eq!(named_color("  GrEeN "), Some((0, 128, 0)));
    // 미지원 이름은 호출부가 폴백을 정한다
    assert_eq!(named_color("mybrand"), None);
    assert_eq!(named_color(""), None);
}

#[test]
fn ui_path_resolves_named_color_through_shared_table() {
    let raw = vec!["[C=green]초록 텍스트[/C]".to_string()];
    let doc = pgml::parse_pgml(&raw[0]).expect("fixture must parse");
    let processed = pgml_editor::ui_renderer::UIRenderer.render_with_raw_lines(&doc, &raw);
    let model = document_to_line_model(&raw, &processed);
    let line = model.row_data(0).expect("line 0 must exist");
    let colored = line
        .spans
        .iter()
        .find(|s| s.has_color)
        .expect("colored span must exist");
    assert_eq!(
        colored.color,
        slint::Color::from_argb_u8(255, 0, 128, 0),
        "UI 경로가 공용 표(= CSS green)와 다른 색을 냈다"
    );
}

#[test]
fn ui_path_falls_back_to_black_for_unknown_name() {
    let raw = vec!["[C=mybrand]브랜드색[/C]".to_string()];
    let doc = pgml::parse_pgml(&raw[0]).expect("fixture must parse");
    let processed = pgml_editor::ui_renderer::UIRenderer.render_with_raw_lines(&doc, &raw);
    let model = document_to_line_model(&raw, &processed);
    let line = model.row_data(0).expect("line 0 must exist");
    let colored = line
        .spans
        .iter()
        .find(|s| s.has_color)
        .expect("colored span must exist");
    assert_eq!(
        colored.color,
        slint::Color::from_argb_u8(255, 0, 0, 0),
        "미지원 이름은 검정 폴백이되 색 속성 자체는 유지된다(패닉 금지)"
    );
    assert!(
        colored.has_color,
        "색 속성이 사라지면 폴백이 아니라 유실이다"
    );
}

#[test]
fn html_path_delegates_named_color_to_css() {
    let doc = pgml::parse_pgml("[C=green]초록 텍스트[/C]").expect("fixture must parse");
    let html = HtmlRenderer.render(&doc).expect("html render");
    assert!(
        html.contains("color:green"),
        "HTML 은 명명색을 CSS 에 위임한다 — 값을 개입시키면 3경로가 갈린다: {html}"
    );
}

#[test]
fn no_path_keeps_its_own_named_color_table() {
    assert!(
        PDF_RENDERER.contains("pgml::renderer::named_color"),
        "PDF 렌더러가 공용 표를 쓰지 않는다 — 자체 표가 되살아나면 UI 와 값이 갈린다"
    );
    assert!(
        EDITOR_ADAPTER_SRC.contains("pgml::renderer::named_color"),
        "UI 어댑터가 공용 표를 쓰지 않는다"
    );
    assert!(
        !PDF_RENDERER.contains("\"green\" => (0, 128, 0)"),
        "PDF 렌더러에 자체 명명색 표가 남아 있다"
    );
    assert!(
        !EDITOR_ADAPTER_SRC.contains("\"green\" => (0, 128, 0)"),
        "UI 어댑터에 자체 명명색 표가 남아 있다"
    );
}
