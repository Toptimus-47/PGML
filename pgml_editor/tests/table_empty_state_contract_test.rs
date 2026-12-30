//! ADR-004 F-7 — 빈 표(WYSIWYG) 진입점 계약.
//!
//! Why 원문 단언인가: Slint 표면은 컴파일 외에 검증 수단이 없다. 빈 상태 블록 · i18n 경유 ·
//! 핸들러의 음수 인덱스 분기 중 하나라도 사라지면 **"빈 표에 커서가 들어가지 않는다"** 결함이
//! 조용히 되살아난다(셀 TouchArea 0개 + WYSIWYG 에서 TextInput 숨김).

const TABLE_SLINT: &str = include_str!("../ui/components/table.slint");
const EDITOR_SLINT: &str = include_str!("../ui/editor.slint");
const TABLE_HANDLERS: &str = include_str!("../src/handlers/table.rs");

/// `fn <name>(` 부터 중괄호 균형으로 본문을 잘라낸다(기존 계약 테스트와 같은 방식).
fn function_body(source: &str, name: &str) -> String {
    let needle = format!("fn {name}(");
    let start = source
        .find(&needle)
        .unwrap_or_else(|| panic!("{name} 을 찾지 못했다"));
    let mut depth = 0usize;
    let mut out = String::new();
    for ch in source[start..].chars() {
        out.push(ch);
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
    }
    out
}

/// `needle` 이후 첫 `{` 부터 중괄호 균형으로 블록을 잘라낸다(조건문 본문 검사용).
fn braced_block(source: &str, needle: &str) -> String {
    let start = source
        .find(needle)
        .unwrap_or_else(|| panic!("{needle} 를 찾지 못했다"));
    let mut depth = 0usize;
    let mut out = String::new();
    let mut started = false;
    for ch in source[start..].chars() {
        if ch == '{' {
            depth += 1;
            started = true;
        }
        out.push(ch);
        if ch == '}' {
            depth -= 1;
            if started && depth == 0 {
                break;
            }
        }
    }
    out
}

#[test]
fn empty_table_state_is_rendered_when_no_rows() {
    assert!(
        TABLE_SLINT.contains("root.rows.length == 0"),
        "빈 상태 블록이 없다 — 행 0개 표에는 포커스 가능 요소가 하나도 남지 않는다"
    );
    assert!(
        TABLE_SLINT.contains("root.row-added(-1, 2)"),
        "빈 상태 ＋ 가 첫 행 신호(row-added -1)를 보내지 않는다"
    );
}

#[test]
fn empty_state_plus_is_gated_by_active() {
    // Why: 비활성 표에서 ＋ 가 눌리면 사용자가 열지도 않은 표의 구조가 바뀐다.
    //   빈 상태 블록(rows.length == 0 조건) 안에서만 검사해야 다른 `is-active` 게이트와 섞이지 않는다.
    let block = braced_block(TABLE_SLINT, "root.rows.length == 0");
    assert!(
        block.contains("if root.is-active"),
        "＋ 가 is-active 게이트 안에 있어야 한다"
    );
    assert!(
        block.contains("root.row-added(-1, 2)"),
        "＋ 클릭이 첫 행 신호를 보내야 한다"
    );
}

#[test]
fn empty_state_hint_goes_through_i18n() {
    assert!(
        TABLE_SLINT.contains("root.strings.table-empty-hint"),
        "빈 상태 안내가 i18n 정본을 경유하지 않는다"
    );
    assert!(
        !TABLE_SLINT.contains("빈 표 — 행 추가"),
        "하드코딩된 한국어 문구가 남아 있다 — i18n 단일 테이블 규칙 위반"
    );
}

#[test]
fn table_receives_strings_from_editor() {
    assert!(
        EDITOR_SLINT.contains("strings: root.strings;"),
        "editor.slint 가 PGMLTable 에 strings 를 배선하지 않는다"
    );
}

#[test]
fn row_added_with_negative_index_is_handled_explicitly() {
    let body = function_body(TABLE_HANDLERS, "handle_table_row_added");
    assert!(
        body.contains("row_idx < 0"),
        "음수 after_row 분기가 없다 — `as usize` 캐스팅 우연에 의존한다"
    );
    assert!(
        body.contains("model.add_row("),
        "행 추가가 add_row 경로를 쓰지 않는다(소스 단언 계약 보호)"
    );
}
