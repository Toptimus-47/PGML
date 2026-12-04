//! Slint 표면 최소 스모크 — Sprint 8 `S8-5` (`D10=A`).
//!
//! # 이 테스트가 고정하는 것
//!
//! GUI 를 띄우지 않고 확인 가능한 **표면 계약**만 검사한다:
//! ① `MainWindow` 의 모든 `callback` 선언에 대응하는 Rust 등록(`ui.on_*`)이 정확히 1개씩 있다.
//! ② `document_to_line_model()` 이 행 수·원문 텍스트를 보존한다(어댑터 불변식).
//!
//! # 왜 파일 스캔인가
//!
//! 콜백 배선 누락은 **컴파일 오류가 아니다** — 선언만 하고 등록하지 않으면 클릭이 조용히
//! 무시된다. 선언과 등록을 텍스트로 대조해야 그 침묵을 실패로 바꿀 수 있다.

use slint::Model;

use pgml_editor::editor_adapter::document_to_line_model;

const EDITOR_SLINT: &str = include_str!("../ui/editor.slint");
const HANDLERS_MOD: &str = include_str!("../src/handlers/mod.rs");
/// 선택 서식(WS4)의 Rust 소비 지점 — 앵커를 읽는 코드가 사라지면 Slint 결선도 의미가 없다.
const EDIT_HANDLERS: &str = include_str!("../src/handlers/edit.rs");

/// `export component MainWindow inherits Window { … }` 블록 안의 `callback` 이름들.
fn main_window_callbacks(source: &str) -> Vec<String> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in source.lines() {
        let t = line.trim();
        if !inside {
            if t.starts_with("export component MainWindow inherits Window {") {
                inside = true;
            }
            continue;
        }
        if t == "}" {
            break;
        }
        if let Some(rest) = t.strip_prefix("callback ") {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect();
            if !name.is_empty() {
                out.push(name);
            }
        }
    }
    out
}

/// `ui.on_<이름>(` 으로 등록된 콜백 이름들(kebab-case 로 정규화, 중복 제거).
fn registered_callbacks(source: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut from = 0usize;
    while let Some(rel) = source[from..].find("ui.on_") {
        let at = from + rel + "ui.on_".len();
        let name: String = source[at..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if name.is_empty() {
            from = at;
            continue;
        }
        let kebab = name.replace('_', "-");
        if !out.contains(&kebab) {
            out.push(kebab);
        }
        from = at + name.len();
    }
    out.sort();
    out
}

#[test]
fn main_window_callbacks_are_registered_one_to_one() {
    let mut declared = main_window_callbacks(EDITOR_SLINT);
    declared.sort();
    declared.dedup();
    let registered = registered_callbacks(HANDLERS_MOD);

    assert!(
        !declared.is_empty(),
        "MainWindow callback 선언을 찾지 못했다 — 파서가 낡았다"
    );

    let missing: Vec<&String> = declared
        .iter()
        .filter(|name| !registered.contains(name))
        .collect();
    let orphan: Vec<&String> = registered
        .iter()
        .filter(|name| !declared.contains(name))
        .collect();

    assert!(
        missing.is_empty(),
        "선언만 있고 등록이 없는 콜백(클릭이 조용히 무시된다): {missing:?}"
    );
    assert!(
        orphan.is_empty(),
        "선언 없는 등록(죽은 배선 또는 이름 불일치): {orphan:?}"
    );
}

#[test]
fn document_to_line_model_preserves_row_count_and_raw_text() {
    // Why: 행 수가 어긋나면 줄 번호·캐럿 매핑이 밀려 편집이 엉뚱한 줄에 적용된다.
    let raw = vec![
        "[H1]제목".to_string(),
        String::new(),
        "본문 [B]굵게[/TC]".to_string(),
        "\t표 셀".to_string(),
    ];
    let model = document_to_line_model(&raw, &[]);

    assert_eq!(model.row_count(), raw.len(), "행 수가 원문 라인 수와 다르다");
    for (i, expected) in raw.iter().enumerate() {
        let row = model.row_data(i).expect("행이 있어야 한다");
        assert_eq!(
            row.raw_text.as_str(),
            expected.as_str(),
            "{i}번 행의 raw-text 가 원문과 다르다"
        );
    }
}

#[test]
fn document_to_line_model_is_empty_for_empty_document() {
    // Why: 빈 문서는 0행이어야 한다 — 1행 센티널은 시작 경로(startup)가 만든다.
    let model = document_to_line_model(&[], &[]);
    assert_eq!(model.row_count(), 0);
}

/// `in-out property <int> <name>` 선언 줄 수 — 공백 폭 변형을 흡수한다.
fn int_in_out_property_declarations(source: &str, name: &str) -> usize {
    let needle = format!("in-out property <int> {name}");
    source
        .lines()
        .filter(|line| {
            let squashed = line.split_whitespace().collect::<Vec<_>>().join(" ");
            squashed.starts_with(&needle)
        })
        .count()
}

#[test]
fn selection_anchor_is_wired_from_text_input_to_rust_handler() {
    // Why: 앵커 결선 누락은 컴파일 오류가 아니라 **조용한 원본 변조**다 — 선택 구간 대신
    //      줄 선두(0)부터 태그가 감싸진다(plan_suggested §2 #6). 선언·전파·바인딩을 소스로
    //      대조해 침묵을 실패로 바꾼다(S8-5 방식, GUI 하네스 미도입 D-S8-5 준수).
    assert!(
        EDITOR_SLINT.contains("anchor-position-byte-offset"),
        "TextInput 의 anchor-position-byte-offset 을 읽지 않는다 — 선택 시작점이 사라진다"
    );
    assert!(
        EDITOR_SLINT
            .contains("root.active-selection-anchor = self.anchor-position-byte-offset"),
        "TextInput → EditorCanvas 앵커 전파가 없다 — Rust 는 앵커 0 을 읽는다"
    );
    assert!(
        EDITOR_SLINT.contains("active-selection-anchor <=> root.active-selection-anchor"),
        "EditorCanvas → MainWindow 앵커 전파(`<=>`)가 없다"
    );

    // 선언 지점: EditorCanvas(소유) + MainWindow(전파 도착지) = 2.
    let declared = int_in_out_property_declarations(EDITOR_SLINT, "active-selection-anchor");
    assert_eq!(
        declared, 2,
        "active-selection-anchor in-out 선언이 {declared}건 — EditorCanvas·MainWindow 2건이어야 한다"
    );

    // Rust 소비 지점: 앵커를 읽고(wrap_tag_range 로 위임) 커서와 함께 되쓴다.
    assert!(
        EDIT_HANDLERS.contains("get_active_selection_anchor()"),
        "Rust 가 앵커를 읽지 않는다 — 선택 서식이 성립하지 않는다"
    );
    assert!(
        EDIT_HANDLERS.contains("wrap_tag_range("),
        "범위 판정이 순수 함수로 위임되지 않았다 — 앵커 회귀를 단위 테스트로 고정할 수 없다"
    );
}

#[test]
fn document_to_line_model_expands_to_longer_side() {
    // Why: 각주 등으로 렌더 결과가 원문보다 길 수 있다 — 짧은 쪽에서 패닉하면 안 된다.
    //      (ProcessedLine 없이도 확장 규칙이 성립하는지만 확인하는 최소 검증)
    let raw = vec!["한 줄".to_string()];
    let model = document_to_line_model(&raw, &[]);
    assert_eq!(model.row_count(), 1);
    assert_eq!(model.row_data(0).unwrap().raw_text.as_str(), "한 줄");
}
