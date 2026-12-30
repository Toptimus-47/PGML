//! 표 행 삭제 진입점 계약 — MV-ED-15.
//!
//! # 결함과 수정
//!
//! 종전에는 행 삭제 UI 진입점이 **없었다** — 모델 [`TableEditViewModel::delete_row`] 만 존재하고
//! Slint 콜백·Rust 핸들러·배선이 전부 비어 있었다. 기존 `delete-requested` 는 **표 전체 삭제**라
//! 이름만 보고 행 삭제로 오해하면 표를 통째로 잃는다.
//!
//! 이 테스트는 **진입점 사슬 전체**를 고정한다(컴포넌트 → 에디터 → 핸들러 → 모델):
//!
//! ```text
//! table.slint  row-deleted(row_idx)  →  editor.slint  table-row-deleted(idx, r)
//!              →  handlers/mod.rs  on_table_row_deleted  →  handlers/table.rs  handle_table_row_deleted
//! ```
//!
//! # 설계 결정 (설계 선행 항목)
//!
//! | 결정 | 선택 | 근거 |
//! |---|---|---|
//! | 버튼 위치 | **포커스된 행의 오른쪽 끝** | 대상 행이 버튼 위치로 확정된다. 헤더의 `+`(열 추가) 옆에 두면 `+`/`−` 가 같은 대상의 추가·삭제로 오독된다 |
//! | 마지막 행 정책 | **최소 1행 유지** (`rows.length > 1` 에서만 버튼 표시 · 핸들러도 같은 조건) | 헤더 행까지 지우면 첫 데이터 행이 헤더로 승격되고 편집 중인 셀 좌표가 다른 내용을 가리킨다 |
//! | 삭제 후 포커스 | 같은 인덱스 유지, **마지막 행을 지웠으면 이전 행** | 삭제하면 다음 행이 같은 인덱스로 내려온다. 마지막 행에서는 이전 행으로 옮겨 표 밖으로 나가지 않는다 |
//! | 이력 | `push_history(None)` 1스텝 | MV-ED-14 와 같은 계약(구조 변경은 병합 금지 · Undo 가 유일한 복구 수단) |
//!
//! # 정직 기록
//!
//! 실제 클릭·`Ctrl+Z` 육안 확인은 `MV-ED-15` 수동 검증 소관이다(이 테스트는 배선과 모델 계약만 본다).

use pgml_editor::table_editor::TableEditViewModel;

const TABLE_SLINT: &str = include_str!("../ui/components/table.slint");
const EDITOR_SLINT: &str = include_str!("../ui/editor.slint");
const HANDLERS_MOD: &str = include_str!("../src/handlers/mod.rs");
const TABLE_HANDLERS: &str = include_str!("../src/handlers/table.rs");

/// 컴포넌트 → 에디터 → 핸들러 → 등록까지 사슬이 끊기지 않는다.
#[test]
fn row_delete_entry_point_is_wired_end_to_end() {
    assert!(
        TABLE_SLINT.contains("callback row-deleted(int);"),
        "PGMLTable 에 row-deleted 콜백이 없다 — 행 삭제 진입점이 사라졌다(MV-ED-15)"
    );
    assert!(
        TABLE_SLINT.contains("root.row-deleted(row_idx);"),
        "컴포넌트가 row-deleted 를 발신하지 않는다 — 버튼은 있는데 아무 일도 일어나지 않는다"
    );
    assert!(
        EDITOR_SLINT.contains("row-deleted(r) => {")
            && EDITOR_SLINT.contains("root.table-row-deleted(idx, r);"),
        "editor.slint 가 컴포넌트의 row-deleted 를 상위로 전달하지 않는다"
    );
    assert!(
        EDITOR_SLINT.contains("table-row-deleted(idx, r) => {"),
        "내부 컴포넌트가 table-row-deleted 를 루트로 전달하지 않는다 — 콜백이 중간에서 멈춘다"
    );
    assert_eq!(
        EDITOR_SLINT
            .matches("callback table-row-deleted(int, int)")
            .count(),
        2,
        "table-row-deleted 선언이 2곳(루트·내부 컴포넌트)에 있어야 한다 — 한쪽만 선언하면 콜백이 전달되지 않는다"
    );
    assert!(
        HANDLERS_MOD.contains("ui.on_table_row_deleted({"),
        "핸들러 등록부에 on_table_row_deleted 가 없다 — 콜백이 Slint 에서 멈춘다"
    );
    assert!(
        TABLE_HANDLERS.contains("fn handle_table_row_deleted("),
        "handle_table_row_deleted 핸들러가 없다"
    );
}

/// 행 삭제는 **최소 1행 유지** — UI 와 핸들러가 같은 조건으로 판정한다.
#[test]
fn row_delete_keeps_at_least_one_row_in_both_layers() {
    assert!(
        TABLE_SLINT.contains("root.rows.length > 1 && root.focused-row == row_idx"),
        "버튼 표시 조건이 '행 2개 이상 + 포커스된 행' 이 아니다 — 헤더만 남는 표에서 삭제가 가능해진다"
    );
    let body = handler_body("handle_table_row_deleted");
    assert!(
        body.contains("model.rows.len() > 1"),
        "핸들러에 최소 1행 가드가 없다 — UI 판정과 모델 판정이 어긋난다"
    );
    assert!(
        body.contains("if row_idx < 0"),
        "핸들러가 음수 인덱스를 먼저 거르지 않는다 — `-1 as usize` 가 경계 검사를 통과한다"
    );
}

/// 삭제 후 포커스 이동 규칙 — 마지막 행을 지웠으면 이전 행으로.
#[test]
fn row_delete_moves_focus_to_a_valid_row() {
    assert!(
        TABLE_SLINT.contains("let remaining = root.rows.length - 1;"),
        "삭제 후 남는 행 수를 계산하지 않는다 — 포커스가 존재하지 않는 행을 가리킬 수 있다"
    );
    assert!(
        TABLE_SLINT.contains("if (row_idx >= remaining)")
            && TABLE_SLINT.contains("root.focused-row = remaining - 1;"),
        "마지막 행 삭제 시 이전 행으로 옮기지 않는다"
    );
}

/// 행 삭제는 이력 1스텝이다(MV-ED-14 와 같은 계약 · 병합 금지).
#[test]
fn row_delete_pushes_exactly_one_history_step() {
    let body = handler_body("handle_table_row_deleted");
    assert_eq!(
        body.matches("push_history").count(),
        1,
        "행 삭제가 이력을 정확히 1스텝만 남겨야 한다(현재 {}회)",
        body.matches("push_history").count()
    );
    assert!(
        body.contains("self.push_history(None);"),
        "행 삭제가 병합 가능한 이력(`Some(line)`)을 남긴다 — 구조 변경은 병합 금지다"
    );
}

/// 모델 계약 — 대상 행만 사라지고 표 구조(행 수·열 폭)가 유지된다.
#[test]
fn delete_row_removes_only_the_target_row() {
    let mut lines = sample_table();
    let mut model = TableEditViewModel::from_raw_lines(&lines, 0).expect("표 파싱 실패");
    assert_eq!(
        model.rows.len(),
        3,
        "샘플 표는 헤더 + 데이터 2행이어야 한다"
    );

    model.delete_row(1);
    model.apply_to_raw_lines(&mut lines).expect("직렬화 실패");

    let reparsed = TableEditViewModel::from_raw_lines(&lines, 0).expect("재파싱 실패");
    assert_eq!(reparsed.rows.len(), 2, "행이 정확히 1개만 줄어야 한다");
    assert_eq!(reparsed.rows[0], vec!["H1".to_string(), "H2".to_string()]);
    assert_eq!(reparsed.rows[1], vec!["C".to_string(), "D".to_string()]);
    assert!(
        reparsed.rows.iter().all(|row| row.len() == 2),
        "행 삭제가 열 폭을 무너뜨렸다 — 셀 그리드가 어긋난다"
    );
    assert_eq!(reparsed.title, "표", "행 삭제가 표 제목을 잃었다");
}

/// 범위 밖 인덱스는 무해해야 한다(패닉 금지).
#[test]
fn delete_row_out_of_range_is_a_no_op() {
    let mut lines = sample_table();
    let mut model = TableEditViewModel::from_raw_lines(&lines, 0).expect("표 파싱 실패");
    let before = model.rows.clone();

    model.delete_row(99);
    assert_eq!(model.rows, before, "범위 밖 인덱스가 표를 변형했다");
    model.apply_to_raw_lines(&mut lines).expect("직렬화 실패");
    let reparsed = TableEditViewModel::from_raw_lines(&lines, 0).expect("재파싱 실패");
    assert_eq!(reparsed.rows.len(), 3);
}

fn sample_table() -> Vec<String> {
    vec![
        "[TBL(표)]".to_string(),
        "H1\tH2".to_string(),
        "A\tB".to_string(),
        "C\tD".to_string(),
        "[/TBL]".to_string(),
    ]
}

/// 핸들러 하나의 본문만 잘라낸다 — 파일 뒤쪽의 다른 `push_history` 호출로 음성 통과하지 않게 한다.
fn handler_body(name: &str) -> &'static str {
    let needle = format!("fn {name}(");
    let start = TABLE_HANDLERS
        .find(&needle)
        .unwrap_or_else(|| panic!("{name} 를 찾지 못했다"));
    let rest = &TABLE_HANDLERS[start..];
    let end = rest.find("\n    pub(crate) fn ").unwrap_or(rest.len());
    &rest[..end]
}
