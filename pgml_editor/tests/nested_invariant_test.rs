//! Sprint 6 회귀 테스트 — 중첩 목록·인용의 raw 1:1 불변식 (ADR-S6 §2.2).
//!
//! 검증 대상:
//! - 평탄화 순서 = raw 줄 순서 (§2.2-3)
//! - `indent_level` 이 중첩 구조에서 파생되는가 (§2.2-4)
//! - 자식 텍스트가 부모 줄에 병합되지 않는가 (자식 폐기 금지, §2.2-5)
//! - 들여쓰기 0 문서에 깊이가 주입되지 않는가 (회귀 0)

use pgml::parse_pgml;
use pgml_editor::process_line::ProcessedLine;
use pgml_editor::ui_renderer::UIRenderer;

/// fixture 로드 + raw 라인 분해를 한 번에 수행한다.
fn load(name: &str) -> String {
    let path = format!("tests/fixtures/{}", name);
    std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("fixture not found: {}", path))
}

fn raw_lines(source: &str) -> Vec<String> {
    source.split('\n').map(|s| s.to_string()).collect()
}

fn render(source: &str) -> Vec<ProcessedLine> {
    let doc = parse_pgml(source).expect("parse should succeed");
    let raw = raw_lines(source);
    UIRenderer.render_with_raw_lines(&doc, &raw)
}

const NESTED_FIXTURES: [&str; 3] = [
    "sample_nested_list.pgml",
    "sample_nested_quote.pgml",
    "sample_nested_mixed.pgml",
];

#[test]
fn s6_processed_line_count_matches_raw_line_count() {
    // ProcessedLine 1개 = raw 1줄. 어긋나면 UI 줄번호·캐럿 매핑이 무너진다.
    for name in NESTED_FIXTURES {
        let source = load(name);
        let raw = raw_lines(&source);
        let lines = render(&source);
        assert_eq!(lines.len(), raw.len(), "{name}: raw 1:1 매핑이 깨졌다");
    }
}

#[test]
fn s6_flattened_order_matches_raw_line_order() {
    // 평탄화(DFS) 순서가 원문 줄 순서와 다르면 텍스트가 다른 줄에 나타난다 — 부분 문자열로 검출한다.
    for name in NESTED_FIXTURES {
        let source = load(name);
        let raw = raw_lines(&source);
        let lines = render(&source);

        for (i, pl) in lines.iter().enumerate() {
            let raw_line = raw[i].trim();
            let clean = pl.clean_text.trim();
            if raw_line.is_empty() || clean.is_empty() {
                continue;
            }
            assert!(
                raw_line.contains(clean),
                "{name} line {i}: '{clean}' 가 raw '{raw_line}' 와 순서가 어긋난다"
            );
        }
    }
}

#[test]
fn s6_indent_level_sequence_matches_nesting() {
    let source = load("sample_nested_list.pgml");
    let lines = render(&source);

    let levels: Vec<u8> = lines
        .iter()
        .filter(|l| l.is_unordered_list || l.is_ordered_list)
        .map(|l| l.indent_level)
        .collect();

    assert_eq!(
        levels,
        vec![0, 1, 1, 2, 0, 0, 1, 0],
        "목록 항목의 깊이가 원문 들여쓰기와 1:1 대응해야 한다"
    );
}

#[test]
fn s6_parent_item_text_is_not_merged_with_children() {
    let source = load("sample_nested_list.pgml");
    let lines = render(&source);

    let parent = lines
        .iter()
        .find(|l| l.clean_text.trim() == "1단계 항목 A")
        .expect("부모 항목 줄이 있어야 한다");

    // Why: 종전 구현은 모든 Paragraph 자식을 병합해 자식 텍스트를 부모 줄에 중복 출력했다.
    assert!(
        !parent.clean_text.contains("2단계"),
        "자식 텍스트가 부모 줄에 병합되었다"
    );
    assert!(
        lines.iter().any(|l| l.indent_level == 2),
        "3단계 항목이 별도 ProcessedLine 으로 렌더되어야 한다"
    );
}

#[test]
fn s6_nested_quote_lines_carry_increasing_indent() {
    let source = load("sample_nested_quote.pgml");
    let lines = render(&source);

    let levels: Vec<u8> = lines
        .iter()
        .filter(|l| l.is_blockquote)
        .map(|l| l.indent_level)
        .collect();

    // 인용문 자식은 한 단계 깊게 렌더된다: 1단계 2줄 → 2단계 → 3단계 → 복귀 1단계.
    assert_eq!(
        levels,
        vec![1, 1, 2, 3, 1],
        "인용 중첩 깊이 전파가 어긋났다"
    );
}

#[test]
fn s6_mixed_fixture_nests_list_and_quote_together() {
    let source = load("sample_nested_mixed.pgml");
    let lines = render(&source);

    assert!(lines.iter().any(|l| l.is_unordered_list));
    assert!(lines.iter().any(|l| l.is_blockquote));
    assert!(
        lines.iter().any(|l| l.indent_level >= 2),
        "혼합 픽스처에는 2단계 이상 중첩이 존재해야 한다"
    );
}

#[test]
fn s6_flat_fixture_has_no_injected_indent() {
    // 들여쓰기 0 문서(기존 종합 픽스처)에서 **인용문 밖** 라인에 깊이가 주입되면 회귀다 (계약 §2.1-4).
    // Why: 인용문 본문은 설계상 depth 1 이다 — 인용 자체가 한 단계 컨테이너이기 때문(ADR-S6 §6.4).
    let source = load("sample_comprehensive.pgml");
    let raw = raw_lines(&source);
    let lines = render(&source);

    assert_eq!(lines.len(), raw.len());
    for (i, line) in lines.iter().enumerate() {
        if line.is_blockquote {
            continue;
        }
        assert_eq!(
            line.indent_level, 0,
            "line {i}: 인용문 밖 라인에 깊이가 주입되었다"
        );
    }
    assert!(
        lines
            .iter()
            .filter(|l| l.is_unordered_list || l.is_ordered_list)
            .all(|l| l.indent_level == 0),
        "평탄 문서의 목록 항목은 모두 최상위(0)여야 한다"
    );
}

#[test]
fn s6_code_block_occupies_all_raw_lines() {
    // Why: `[CD]` 블록은 여는 줄 + 본문 + 닫는 줄을 점유한다. 종전 `code_raw_line_count = 1` 은
    //      나머지 줄을 "미배정 빈 라인"으로 만들어 표시 높이·블록 경계를 어긋나게 했다 (ADR-S6F §3.4, F11).
    let source = "[CD rust]\nfn a() {\n    b();\n}\n[/CD]";
    let raw = raw_lines(source);
    let lines = render(source);

    assert_eq!(lines.len(), raw.len(), "raw 1:1 매핑이 깨졌다");
    assert_eq!(
        lines.iter().filter(|l| l.is_code_start).count(),
        1,
        "코드 카드는 시작 줄 1개에만 실려야 한다"
    );
    // 본문 3줄 + 닫기 태그 1줄 = 시작 줄 이후 4줄이 모두 코드 블록 소속이다.
    assert_eq!(
        lines.iter().filter(|l| l.is_code_content).count(),
        4,
        "코드 블록 소속 줄(본문 3 + 닫기 1)은 is_code_content 로 표식되어야 한다"
    );
    assert_eq!(
        lines.iter().filter(|l| l.is_code_start).count()
            + lines.iter().filter(|l| l.is_code_content).count(),
        raw.len(),
        "코드 블록 점유 줄 수의 합이 raw 줄 수와 같아야 한다"
    );
}

#[test]
fn s6_quote_list_fixture_keeps_list_flags_inside_quote() {
    // Why: 인용 루트가 자식 목록의 식별 플래그를 덮어쓰면 Slint 분기에서 표식이 사라진다
    //      (ADR-S6F §3.1-1, F1). 플래그 조합 자체를 회귀로 고정한다.
    let source = load("sample_nested_quote_list.pgml");
    let raw = raw_lines(&source);
    let lines = render(&source);

    assert_eq!(lines.len(), raw.len(), "raw 1:1 매핑");
    assert!(
        lines.iter().any(|l| l.is_blockquote && l.is_unordered_list),
        "인용 속 비순서 목록 줄은 인용 + 목록 플래그를 동시에 가져야 한다"
    );
    assert!(
        lines.iter().any(|l| l.is_blockquote && l.is_ordered_list),
        "인용 속 순서 목록 줄도 마찬가지다"
    );
}

#[test]
fn s6_deep_fixture_reaches_depth_four() {
    let source = load("sample_nested_deep.pgml");
    let raw = raw_lines(&source);
    let lines = render(&source);

    assert_eq!(lines.len(), raw.len(), "raw 1:1 매핑");
    assert!(
        lines.iter().any(|l| l.indent_level >= 4),
        "깊이 4 중첩이 표시 깊이로 전달되어야 한다"
    );
    // 들여쓰기는 표시 전용 — 원문 텍스트에 주입되지 않는다 (ADR-004 G7).
    assert!(
        lines.iter().all(|l| !l.clean_text.starts_with('\t')),
        "clean_text 에 들여쓰기가 주입되었다"
    );
}

#[test]
fn s6_special_blocks_receive_depth_when_nested() {
    // 렌더러 단위 계약: 문단·헤더·표·코드·HR·각주는 전달받은 depth 를 indent_level 로 반영한다.
    // Why: D1=A(중첩은 목록·인용 한정)에서도 렌더러는 깊이를 받을 수 있어야 하며,
    //      D1=B 재개 시 재작업이 없어야 한다 (ADR-S6F §3.1-3, F2·F3).
    use pgml::ast::{Block, BlockType, InlineSpan, TableCell, TableRow};
    use pgml_editor::ui::render_block_with_raw;

    let raw = |_: usize| String::new();

    let para = Block::new(BlockType::Paragraph {
        inline: vec![InlineSpan::new("문단")],
    });
    let lines = render_block_with_raw(&para, &raw, 1, 2);
    assert_eq!(lines[0].indent_level, 2, "문단 depth 전파");

    let heading = Block::new(BlockType::Heading {
        level: 3,
        inline: vec![InlineSpan::new("헤더")],
    });
    let lines = render_block_with_raw(&heading, &raw, 1, 2);
    assert_eq!(lines[0].indent_level, 2, "헤더 depth 전파");

    let table = Block::new(BlockType::Table {
        name: None,
        rows: vec![TableRow::new(vec![TableCell::new(vec![InlineSpan::new(
            "a",
        )])])],
    });
    let lines = render_block_with_raw(&table, &raw, 3, 2);
    assert!(
        lines.iter().all(|l| l.indent_level == 2),
        "표의 모든 줄이 depth 를 받아야 한다"
    );

    let code = Block::new(BlockType::CodeBlock {
        language: None,
        code: "a\nb".to_string(),
    });
    let lines = render_block_with_raw(&code, &raw, 4, 2);
    assert_eq!(lines.len(), 4, "여는 줄 + 본문 2줄 + 닫는 줄");
    assert!(
        lines.iter().all(|l| l.indent_level == 2),
        "코드 블록의 모든 줄이 depth 를 받아야 한다"
    );

    let hr = Block::new(BlockType::HorizontalRule);
    let lines = render_block_with_raw(&hr, &raw, 1, 3);
    assert_eq!(lines[0].indent_level, 3, "수평선 depth 전파");

    let footnote = Block::new(BlockType::Footnote {
        label: None,
        children: vec![],
    });
    let lines = render_block_with_raw(&footnote, &raw, 1, 2);
    assert_eq!(lines[0].indent_level, 2, "각주 depth 전파");
}
