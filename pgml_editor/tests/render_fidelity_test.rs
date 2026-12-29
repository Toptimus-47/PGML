//! 렌더 충실도 회귀 — 수동 검증(`Mola_mola.pgml`)에서 드러난 4건을 표면 계약으로 고정한다.
//!
//! # 고정 대상
//! 1. **줄 끝 각주 마커**: 파서는 각주 참조를 `text=""` + `FootnoteRef` 스팬으로 만든다.
//!    텍스트가 비었다는 이유로 지우면 상단첨자 렌더 분기가 영원히 실행되지 않는다.
//! 2. **HEX 이중 접두 금지**: `ColorVal::Hex` 는 `#` 를 포함한다 — 한 번 더 붙이면 `##rrggbb`
//!    이 되어 소비 측 파서가 전부 실패한다(UI 검정 폴백 / HTML 색 스팬 탈락).
//! 3. **CMYK 하향 변환**: CSS 에 `cmyk()` 가 없으므로 `rgb()` 로 내려와야 색이 남는다.
//! 4. **코드 블록 언어 라벨 분리**: `code_content` 는 코드 본문만 담는다(`[python]` 이 첫 줄로
//!    새면 코드로 오인된다).
//!
//! # 왜 픽스처를 인라인으로 두는가
//! 저장소 루트의 실문서에 의존하면 그 파일이 없을 때 테스트가 깨진다. 여기서는 최소 재현
//! 입력을 직접 만든다.

use pgml::parse_pgml;
use pgml_editor::process_line::ProcessedLine;
use pgml_editor::ui_renderer::UIRenderer;

fn render(src: &str) -> Vec<ProcessedLine> {
    let raw: Vec<String> = src.lines().map(|l| l.to_string()).collect();
    let doc = parse_pgml(src).expect("fixture must parse");
    UIRenderer.render_with_raw_lines(&doc, &raw)
}

/// 스팬이 있는 첫 라인 — 인라인 서식 검증용.
fn first_span_line(lines: &[ProcessedLine]) -> &ProcessedLine {
    lines
        .iter()
        .find(|l| !l.spans.is_empty())
        .expect("fixture must render at least one line with spans")
}

fn colors_of(line: &ProcessedLine) -> Vec<&str> {
    line.spans
        .iter()
        .filter(|s| s.has_color)
        .map(|s| s.color.as_str())
        .collect()
}

#[test]
fn footnote_marker_survives_at_end_of_paragraph_line() {
    let lines = render("본문 문장이다.[fn]각주 내용이다.[/fn]");
    let line = first_span_line(&lines);
    assert!(
        line.spans.iter().any(|s| s.footnote == Some(1)),
        "줄 끝 각주 참조 스팬이 사라졌다 — 상단첨자 마커가 화면에서 보이지 않는다: {:?}",
        line.spans
    );
}

/// D1=A — 각주 본문은 마커 **바로 뒤**에 인라인으로 붙는다(문서 끝 섹션 방식이 아니다).
#[test]
fn footnote_body_is_attached_inline_after_marker() {
    let lines = render("본문이다.[fn]각주 내용이다.[/fn]");
    let line = first_span_line(&lines);
    let marker_pos = line
        .spans
        .iter()
        .position(|s| s.footnote == Some(1) && s.text.is_empty())
        .expect("마커 스팬(빈 텍스트 + footnote)이 있어야 한다");
    let body = line
        .spans
        .get(marker_pos + 1)
        .expect("본문 스팬이 마커 바로 뒤에 있어야 한다");
    assert_eq!(body.footnote, Some(1), "본문 스팬도 각주 번호를 싣는다");
    assert_eq!(body.text.trim(), "각주 내용이다.");
    assert!(
        body.text.starts_with(' '),
        "본문은 공백으로 분리되어 본문 문장과 붙지 않는다"
    );
}

/// 라벨이 있는 각주는 `[라벨] ` 접두로 병기된다 — 원문 `[fn 반올림]` 의 의도를 보존한다.
#[test]
fn footnote_label_is_prefixed_to_body() {
    let lines = render("문장.[fn 반올림]추정치다.[/fn]");
    let line = first_span_line(&lines);
    let body = line
        .spans
        .iter()
        .find(|s| s.footnote == Some(1) && !s.text.is_empty())
        .expect("본문 스팬이 있어야 한다");
    assert_eq!(body.text.trim(), "[반올림] 추정치다.");
}

/// `clean_text == 스팬 텍스트 연결` 불변식이 각주 본문 주입 후에도 유지된다.
#[test]
fn clean_text_matches_span_texts_with_footnote() {
    let lines = render("문장.[fn]각주다.[/fn]");
    let line = first_span_line(&lines);
    let joined: String = line.spans.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(
        line.clean_text, joined,
        "clean_text 가 스팬 텍스트 연결과 어긋나면 빈 스팬 폴백 렌더가 다른 텍스트를 그린다"
    );
    assert!(
        line.clean_text.contains("각주다."),
        "clean_text 에 각주 본문이 반영되어야 한다"
    );
}

#[test]
fn hex_color_is_not_double_prefixed() {
    let lines = render("[C=#087F68]우회로[/C]");
    assert_eq!(
        colors_of(first_span_line(&lines)),
        vec!["#087F68"],
        "HEX 색이 `##` 로 이중 접두됐다 — 소비 측 파서가 전부 실패한다"
    );
}

#[test]
fn short_hex_color_is_not_double_prefixed() {
    let lines = render("[C=#175]전기[/C]");
    assert_eq!(
        colors_of(first_span_line(&lines)),
        vec!["#175"],
        "3자리 HEX 도 접두가 하나만 붙어야 한다"
    );
}

#[test]
fn cmyk_color_is_lowered_to_css_rgb() {
    let lines = render("[C(0,75,90,20)]두 번의 주행[/C]");
    assert_eq!(
        colors_of(first_span_line(&lines)),
        vec!["rgb(204,51,20)"],
        "CSS 에 cmyk() 가 없다 — rgb() 로 내려오지 않으면 색이 통째로 버려진다"
    );
}

#[test]
fn code_block_language_label_is_not_code_text() {
    let lines = render("[CD python]\nprint(1)\n[/CD]");
    let start = lines
        .iter()
        .find(|l| l.is_code_start)
        .expect("code start line must exist");
    assert_eq!(
        start.code_content, "print(1)",
        "언어 라벨이 코드 첫 줄로 새면 사용자가 `[python]` 을 코드로 오인한다"
    );
    assert!(
        !start.code_content.contains("[python]"),
        "code_content 에 태그 형태의 언어 라벨이 남았다"
    );
}
