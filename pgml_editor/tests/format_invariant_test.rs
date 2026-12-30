//! 포맷 정규화 불변식 — `S7-3a` / ADR-S7 §2.4.
//!
//! 고정하는 것(계약):
//! 1. **멱등** — `format(format(x)) == format(x)`
//! 2. **구조 항등** — `trailing_ws_insensitive_eq(parse(format(x)), parse(x))`
//!
//! 구조 항등에 [`pgml::serialize::structural_eq`] 가 아니라 후행 공백 무시 프로젝션을 쓰는 이유는
//! 규칙 2(라인 후행 공백 제거)가 인라인 텍스트를 바꾸기 때문이다(ADR-S7 §2.4 부록 — A안).

use pgml::format::{normalize_lines, trailing_ws_insensitive_eq};
use pgml::parse_pgml;

/// 불변식을 실행할 픽스처 전건.
///
/// Why: 디렉터리 열거(`read_dir`)를 쓰지 않는다 — 픽스처가 늘어날 때 조용히 빠지지 않도록
///      계약 대상 목록을 코드에 고정한다.
const FIXTURES: &[&str] = &[
    "sample_basic.pgml",
    "sample_complex.pgml",
    "sample_comprehensive.pgml",
    "sample_error.pgml",
    "sample_format_stress.pgml",
    "sample_nested_deep.pgml",
    "sample_nested_list.pgml",
    "sample_nested_mixed.pgml",
    "sample_nested_quote.pgml",
    "sample_nested_quote_list.pgml",
];

fn load_fixture(name: &str) -> String {
    let path = format!("tests/fixtures/{}", name);
    std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("fixture not found: {}", path))
}

/// 운영 경로와 동일한 변환: 문자열 → 라인 벡터 → 정규화 → 문자열.
fn format_source(source: &str) -> String {
    let raw: Vec<String> = source.split('\n').map(|s| s.to_string()).collect();
    normalize_lines(&raw).join("\n")
}

#[test]
fn s7_3a_format_is_idempotent_on_all_fixtures() {
    for name in FIXTURES {
        let source = load_fixture(name);
        let once = format_source(&source);
        let twice = format_source(&once);
        assert_eq!(once, twice, "멱등 위반: {}", name);
    }
}

#[test]
fn s7_3a_format_preserves_structure_on_all_fixtures() {
    for name in FIXTURES {
        let source = load_fixture(name);
        let formatted = format_source(&source);
        let before =
            parse_pgml(&source).unwrap_or_else(|e| panic!("원문 파싱 실패 {}: {}", name, e));
        let after =
            parse_pgml(&formatted).unwrap_or_else(|e| panic!("포맷 후 파싱 실패 {}: {}", name, e));
        assert!(
            trailing_ws_insensitive_eq(&before, &after),
            "구조 항등 위반: {}\n--- formatted ---\n{:?}",
            name,
            formatted
        );
    }
}

#[test]
fn s7_3a_stress_fixture_exercises_normalization() {
    let source = load_fixture("sample_format_stress.pgml");
    let formatted = format_source(&source);
    assert_ne!(
        formatted, source,
        "스트레스 픽스처는 규칙이 실제로 작동해야 한다"
    );
    assert!(
        !formatted.starts_with('\n'),
        "규칙 4: 파일 선두 빈 줄이 제거되어야 한다"
    );
    assert!(
        !formatted.contains("[H1] 포맷 정규화 스트레스   \n"),
        "규칙 2: 내용 라인 후행 공백이 제거되어야 한다"
    );
    assert!(
        formatted.contains("let x = 1;   \n"),
        "예외 구간: 코드 블록 내부 후행 공백은 보존되어야 한다"
    );
    assert!(
        formatted.contains("A\tB\t\n"),
        "예외 구간: 표 말미 빈 셀(후행 탭)은 보존되어야 한다"
    );
}
