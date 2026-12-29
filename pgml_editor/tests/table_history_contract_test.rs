//! 표 편집 이력 계약 — MV-ED-14 (표 구조 변경이 Undo 대상인가).
//!
//! # 왜 소스 계약 테스트인가
//!
//! 결함은 **렌더 결과가 아니라 배선 누락**이다 — 표 구조를 바꾸는 핸들러가 `sync_document()` 만
//! 부르고 `push_history()` 를 부르지 않아, Undo 가 그 변경을 건너뛰고 표 밖의 직전 편집을
//! 되돌렸다. GUI 를 띄우지 않고는(하네스 미도입 · `D-S8-5`) `EditorHandlers` 를 만들 수 없으므로
//! ([`EditorHandlers::with_stores`] 는 Slint `MainWindow` 를 요구한다) 배선 자체를 원문 계약으로
//! 고정한다 — [`layout_contract_test.rs`](layout_contract_test.rs) 와 같은 방식이다.
//!
//! # 이 테스트가 고정하는 것
//!
//! 1. 표 제목·행·열 변경, 표 삭제·삽입 **5지점 모두** 이력 1스텝을 남긴다.
//! 2. 구조 변경은 **병합하지 않는다**(`push_history(None)`) — `Some(line)` 을 쓰면 500ms 창 안의
//!    두 구조 변경이 한 스텝으로 합쳐져 한 번의 Undo 로 둘 다 사라진다.
//! 3. 셀 편집 확정 경로는 이력을 **다시** 남기지 않는다(`apply_cell_edit` 이 이미 남겼다).
//!
//! # 정직 기록
//!
//! 실제 `Ctrl+Z` 육안 확인은 `MV-ED-14` 수동 검증 소관이다(이 테스트는 배선만 본다).

/// 표 편집 핸들러 원문 — 컴파일 시점 고정(핸들러를 고치면 rustc 가 재컴파일한다).
const TABLE_HANDLERS: &str = include_str!("../src/handlers/table.rs");

/// 표 구조·제목을 바꾸는 5개 핸들러.
const STRUCTURE_HANDLERS: &[&str] = &[
    "handle_table_title_edited",
    "handle_table_row_added",
    "handle_table_col_added",
    "handle_table_delete",
    "handle_insert_table",
];

/// 표 구조·제목 변경 5지점이 모두 이력 1스텝을 남긴다.
#[test]
fn table_structure_changes_push_history() {
    for name in STRUCTURE_HANDLERS {
        let body = function_body(TABLE_HANDLERS, name);
        assert!(
            body.contains("self.push_history(None);"),
            "{name} 이 이력을 남기지 않는다 — Undo 가 표 구조 변경을 건너뛰고 표 밖의 직전 편집을 \
             되돌린다(MV-ED-14). `self.push_history(None);` 를 변경 직후에 추가하라"
        );
    }
}

/// 구조 변경은 병합 금지 — `Some(line)` 을 쓰면 500ms 창 안의 두 구조 변경이 한 스텝이 된다.
#[test]
fn table_structure_changes_never_merge_into_one_step() {
    for name in STRUCTURE_HANDLERS {
        let body = function_body(TABLE_HANDLERS, name);
        assert!(
            !body.contains("push_history(Some("),
            "{name} 이 라인 병합 이력(`Some(line)`)을 쓴다 — 500ms 안에 행을 두 번 추가하면 \
             한 번의 Undo 로 둘 다 사라진다. 구조 변경은 `push_history(None)` 이어야 한다"
        );
    }
}

/// 셀 편집 확정은 두 번째 스텝을 남기지 않는다 — `apply_cell_edit` 이 이미 1스텝을 남겼다.
#[test]
fn cell_confirm_does_not_push_a_second_step() {
    let confirm = function_body(TABLE_HANDLERS, "handle_table_cell_confirm_edit");
    assert!(
        !confirm.contains("push_history"),
        "handle_table_cell_confirm_edit 이 이력을 또 남긴다 — 셀 편집 1회가 2스텝이 되어 \
         Ctrl+Z 를 두 번 눌러야 원래 문장으로 돌아간다"
    );
    let cell_edit = function_body(TABLE_HANDLERS, "apply_cell_edit");
    assert_eq!(
        cell_edit.matches("push_history").count(),
        1,
        "apply_cell_edit 은 정확히 1스텝만 남겨야 한다(현재 {}회)",
        cell_edit.matches("push_history").count()
    );
}

/// 추출기가 **진짜 본문**을 돌려주는지 확인한다 — 빈 문자열이나 다른 함수를 잘라 오면 위 계약은
/// 전부 무의미해진다(음성 통과 방지).
#[test]
fn body_extractor_returns_real_handler_bodies() {
    let row_added = function_body(TABLE_HANDLERS, "handle_table_row_added");
    assert!(
        row_added.contains("model.add_row(") && row_added.contains("apply_to_raw_lines"),
        "handle_table_row_added 본문 추출이 실패했다 — 추출 결과: {}",
        &row_added[..row_added.len().min(200)]
    );
    let delete = function_body(TABLE_HANDLERS, "handle_table_delete");
    assert!(
        delete.contains("lines.drain(") && delete.contains("find_table_end"),
        "handle_table_delete 본문 추출이 실패했다"
    );
}

/// `fn <name>(` 부터 짝이 맞는 닫는 중괄호까지를 돌려준다.
///
/// Why 중괄호 세기를 쓰는가: 함수 본문에 중괄호가 들어 있는 문자열(`format!("{}\t{}")`)과 주석이
/// 있어 단순 검색으로는 끝을 알 수 없다. 리터럴·주석을 건너뛰며 센다.
fn function_body<'a>(source: &'a str, fn_name: &str) -> &'a str {
    let needle = format!("fn {fn_name}(");
    let start = source
        .find(&needle)
        .unwrap_or_else(|| panic!("{fn_name} 를 찾지 못했다 — 이름이 바뀌었는지 확인하라"));

    let mut index = start;
    let mut depth = 0usize;
    let mut opened = false;
    while index < source.len() {
        if let Some(next) = skip_literal_or_comment(source, index) {
            index = next;
            continue;
        }
        let ch = source[index..]
            .chars()
            .next()
            .expect("인덱스는 char 경계에서만 진행한다");
        match ch {
            '{' => {
                depth += 1;
                opened = true;
            }
            '}' => {
                if opened && depth == 0 {
                    panic!("{fn_name} 본문의 중괄호 짝이 맞지 않는다");
                }
                depth -= 1;
                if opened && depth == 0 {
                    return &source[start..index + 1];
                }
            }
            _ => {}
        }
        index += ch.len_utf8();
    }
    panic!("{fn_name} 본문이 닫히지 않았다");
}

/// 문자열·문자 리터럴·주석이 `index` 에서 시작하면 **그 다음 위치**를 돌려준다.
///
/// 문자 리터럴은 `'x'`·`'\n'` 형태만 인식한다 — 라이프타임(`&'a str`)을 문자 리터럴로 오인하면
/// 그 뒤의 중괄호를 통째로 삼킨다.
fn skip_literal_or_comment(source: &str, index: usize) -> Option<usize> {
    let rest = &source[index..];
    if rest.starts_with("//") {
        return Some(rest.find('\n').map_or(source.len(), |n| index + n + 1));
    }
    if rest.starts_with("/*") {
        return Some(rest.find("*/").map_or(source.len(), |n| index + n + 2));
    }
    if rest.starts_with('"') {
        let bytes = rest.as_bytes();
        let mut offset = 1usize;
        while offset < bytes.len() {
            match bytes[offset] {
                b'\\' => offset += 2,
                b'"' => return Some(index + offset + 1),
                _ => offset += 1,
            }
        }
        return Some(source.len());
    }
    if rest.starts_with('\'') {
        let bytes = rest.as_bytes();
        if bytes.get(1) == Some(&b'\\') {
            // `'\n'`·`'\''` 같은 이스케이프 리터럴
            return rest[2..].find('\'').map(|n| index + 2 + n + 1);
        }
        if bytes.get(2) == Some(&b'\'') {
            return Some(index + 3);
        }
        return None; // 라이프타임 표기 — 리터럴이 아니다
    }
    None
}
