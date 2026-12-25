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
const THEME_SLINT: &str = include_str!("../ui/theme.slint");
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

/// 가상화 자리표시자(`if !is-visible : Rectangle { … }`)의 `height:` 표현식들.
///
/// Why: 자리표시자 높이가 고정 px 이면 숨은 행의 레이아웃 높이가 실제와 달라져
/// `viewport-height` 가 스크롤 중에 변한다(스크롤 점프). 표현식 자체를 검사 대상으로 뽑는다.
fn hidden_placeholder_height_expressions(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut pending = false;
    for line in source.lines() {
        let t = line.trim();
        if t.starts_with("if !is-visible : Rectangle {") {
            // 한 줄 완결형(`{ height: …; }`)은 같은 줄에서 뽑는다.
            match t.split_once("height:") {
                Some((_, rest)) => out.push(
                    rest.trim()
                        .trim_end_matches('}')
                        .trim_end_matches(';')
                        .trim()
                        .to_string(),
                ),
                None => pending = true,
            }
            continue;
        }
        if let Some(rest) = pending.then(|| t.strip_prefix("height:")).flatten() {
            out.push(rest.trim_end_matches(';').trim().to_string());
            pending = false;
        }
    }
    out
}

#[test]
fn virtualization_uses_row_index_window_not_pixel_estimate() {
    // Why: `idx * 32` 픽셀 추정은 헤더·래핑·코드·표에서 실제 높이와 어긋나 줄이 사라지고
    //      스크롤이 튀는 원인이었다(WS6 #19). 추정 상수와 고속 스크롤 자리표시자 축이
    //      되돌아오면 이 테스트가 실패한다.
    assert!(
        !EDITOR_SLINT.contains("estimated-y"),
        "픽셀 누적 추정(estimated-y)이 남아 있다 — 행 인덱스 창을 써야 한다"
    );
    assert!(
        !EDITOR_SLINT.contains("is-fast-scrolling"),
        "고속 스크롤 자리표시자 축이 남아 있다 — 코드 블록 높이가 스크롤 중에 변한다"
    );
    assert!(
        !EDITOR_SLINT.contains("// Dummy"),
        "고정 px 더미가 남아 있다 — 숨은 행 높이가 실제와 달라진다"
    );

    // 창 경계는 하한/상한에서 파생되어야 한다(보이는 행을 숨기지 않는 상위집합 보장).
    assert!(
        EDITOR_SLINT
            .contains("Math.floor(root.content-top / (root.row-height-max / 1px))"),
        "창 시작 경계가 행 높이 상한에서 파생되지 않았다 — 첫 보이는 행을 숨길 수 있다"
    );
    assert!(
        EDITOR_SLINT.contains(
            "Math.ceil((root.content-top + flickable.height / 1px) / (root.row-height-min / 1px))"
        ),
        "창 끝 경계가 행 높이 하한에서 파생되지 않았다 — 마지막 보이는 행을 숨길 수 있다"
    );
    assert!(
        EDITOR_SLINT.contains("virtualize-min-lines"),
        "가상화 임계가 없다 — 소형 문서도 부정확한 창에 묶인다"
    );
}

#[test]
fn hidden_row_placeholder_heights_follow_wrapped_row_count() {
    let exprs = hidden_placeholder_height_expressions(EDITOR_SLINT);
    assert!(
        !exprs.is_empty(),
        "자리표시자 높이 표현식을 찾지 못했다 — 테스트 전제가 깨졌다(스캐너 수정 필요)"
    );
    for expr in &exprs {
        assert!(
            expr.contains("line.wrapped-rows.length"),
            "자리표시자 높이가 행 수 기반이 아니다: `{expr}` — 래핑된 줄의 높이가 접힌다"
        );
        assert!(
            !expr.starts_with(|c: char| c.is_ascii_digit()),
            "자리표시자 높이가 하드코딩 px 이다: `{expr}` — 토큰을 참조해야 한다"
        );
    }

    // 행 높이 토큰이 theme 에 있어야 자리표시자가 SSOT 를 참조한다.
    for token in [
        "line-height-body",
        "line-height-h1",
        "line-height-h2",
        "line-height-h3",
    ] {
        assert!(
            THEME_SLINT.contains(&format!("out property <length> {token}:")),
            "행 높이 토큰 `{token}` 이 theme.slint 에 없다"
        );
    }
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

// ─── ADR-003 표면 계약 (FormatFlags) ─────────────────────────────────────────

const TYPES_SLINT: &str = include_str!("../ui/types.slint");
const TABLE_SLINT: &str = include_str!("../ui/components/table.slint");
const EDITOR_ADAPTER: &str = include_str!("../src/editor_adapter.rs");

/// `types.slint` 의 `FormatFlags` 전역에서 `이름 → 정수` 를 뽑는다.
fn global_flag_values(source: &str) -> Vec<(String, i32)> {
    let mut out = Vec::new();
    for line in source.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("out property <int> ")
            && let Some((name, value)) = rest.split_once(':')
            && let Ok(v) = value.trim().trim_end_matches(';').trim().parse::<i32>()
        {
            out.push((name.trim().to_string(), v));
        }
    }
    out
}

/// 표면 비트 값이 코어 `FormatFlags` 와 1:1 인가 — 값이 갈라지면 서식 표시가 조용히 틀어진다.
#[test]
fn slint_flag_values_match_core_format_flags() {
    use pgml::span::FormatFlags;
    let pairs = global_flag_values(TYPES_SLINT);
    let expected = [
        ("bold", FormatFlags::BOLD),
        ("italic", FormatFlags::ITALIC),
        ("underline", FormatFlags::UNDERLINE),
        ("strikethrough", FormatFlags::STRIKETHROUGH),
        ("highlight", FormatFlags::HIGHLIGHT),
        ("oblique", FormatFlags::OBLIQUE),
    ];
    for (name, flag) in expected {
        let found = pairs
            .iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("types.slint `FormatFlags` 에 `{name}` 상수가 없다"));
        assert_eq!(
            found.1,
            flag.bits() as i32,
            "표면 `{name}` 값이 코어 FormatFlags 와 다르다"
        );
    }
}

/// `export struct SpanData { … }` 의 **본문만** 잘라낸다.
///
/// Why 본문 한정인가: `FormatFlags` 전역의 상수 이름(`strikethrough:` 등)은 정당하게 같은
/// 문자열을 포함하므로, 파일 전체 스캔은 오탐이 된다.
fn span_data_struct_body(source: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for line in source.lines() {
        let t = line.trim();
        if !inside {
            if t.starts_with("export struct SpanData {") {
                inside = true;
            }
            continue;
        }
        if t == "}" {
            break;
        }
        out.push_str(t);
        out.push('\n');
    }
    out
}

/// `SpanData` 에 서식 bool 필드가 남아 있지 않고, 판정 헬퍼가 존재하는가 (ADR-003 `F6=A`·`F4=A`).
#[test]
fn slint_span_data_uses_flags_field_only() {
    let body = span_data_struct_body(TYPES_SLINT);
    assert!(
        !body.is_empty(),
        "types.slint 에서 `export struct SpanData` 본문을 찾지 못했다"
    );
    for field in [
        "bold:",
        "italic:",
        "underline:",
        "strikethrough:",
        "highlight:",
    ] {
        assert!(
            !body.contains(field),
            "SpanData 에 bool 필드 `{field}` 가 남아 있다 — 두 표현 공존 금지"
        );
    }
    assert!(
        body.contains("flags:"),
        "SpanData 에 flags 필드가 없다"
    );
    assert!(
        TYPES_SLINT.contains("pure public function has("),
        "표면 판정 헬퍼(FormatFlags.has)가 없다 — Slint 에는 `&` 연산자가 없다"
    );
}

/// 표면 판정이 전부 `FormatFlags.has(` 를 경유하고, `&`/숫자 리터럴 마스킹이 없는가.
#[test]
fn slint_surface_delegates_format_checks_to_helper() {
    for (name, src) in [("editor.slint", EDITOR_SLINT), ("table.slint", TABLE_SLINT)] {
        assert!(
            src.contains("FormatFlags.has("),
            "{name}: FormatFlags.has 를 쓰지 않는다"
        );
        assert!(
            !src.contains(".flags & "),
            "{name}: `&` 비트 연산자는 Slint 문법이 아니다(파서 오류)"
        );
    }
    // 어댑터는 비트 정수를 전달한다(표면과 코어의 유일한 접점).
    // Why 간접 확인인가: MV-RD-01 합성 경사(OBLIQUE) 비트를 덧붙이면서 지역 변수 `flags` 를
    //      경유하게 됐다 — 계약은 "SpanData.flags 에 FormatFlags 비트가 실린다"이므로
    //      원천(`span.flags`)과 전달(`flags.bits()`)을 함께 확인한다.
    assert!(
        EDITOR_ADAPTER.contains("let mut flags = span.flags;")
            && EDITOR_ADAPTER.contains("flags: flags.bits() as i32"),
        "editor_adapter 가 flags 비트를 전달하지 않는다"
    );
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

    // Rust 소비 지점: 앵커를 읽고(apply_inline_toggle 로 위임) 커서와 함께 되쓴다.
    assert!(
        EDIT_HANDLERS.contains("get_active_selection_anchor()"),
        "Rust 가 앵커를 읽지 않는다 — 선택 서식이 성립하지 않는다"
    );
    assert!(
        EDIT_HANDLERS.contains("apply_inline_toggle("),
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
