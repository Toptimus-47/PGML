//! 테이블 편집 핸들러.
//!
//! [`super::EditorHandlers`]에 메서드를 추가한다.

use crate::handlers::EditorHandlers;
use crate::table_editor::{TableEditViewModel, find_table_end};

impl EditorHandlers {
    /// Apply a cell edit to raw_lines WITHOUT triggering a full re-render.
    /// This preserves raw PGML tags (e.g. [B]) during active editing.
    /// Call `handle_table_cell_confirm_edit` later to sync the document.
    fn apply_cell_edit(&self, line_idx: usize, row_idx: usize, col_idx: usize, new_text: &str) {
        let result = {
            let mut lines = self.raw_lines.borrow_mut();
            match TableEditViewModel::from_raw_lines(&lines, line_idx) {
                Some(mut model) => {
                    model.edit_cell(row_idx, col_idx, new_text.to_string());
                    Some(model.apply_to_raw_lines(&mut lines))
                }
                None => None,
            }
        };
        match result {
            Some(Ok(_)) => {
                *self.is_dirty.borrow_mut() = true;
                // Why: raw_lines 를 직접 변경했으므로 캐시 세대를 전진시킨다 (S4-4).
                self.bump_version();
                self.push_history(None); // S4-5: 셀 편집은 병합 금지(D2=A)
                // Update document_text so file-save sees the latest content,
                // but skip refresh_model() to avoid stripping PGML tags during editing.
                if let Some(ui) = self.ui.upgrade() {
                    let full = self.raw_lines.borrow().join("\n");
                    ui.set_document_text(full.into());
                }
            }
            // Why: 셀에 구분자가 섞여 직렬화 불가 → 원본 보존 후 오류 표시 (D5).
            Some(Err(e)) => self.toast(e),
            None => {}
        }
    }

    /// Called on every keystroke in a table cell — updates raw_lines only, no re-render.
    pub(crate) fn handle_table_cell_edited(
        &self,
        line_idx: i32,
        row_idx: i32,
        col_idx: i32,
        new_text: &str,
    ) {
        self.apply_cell_edit(
            line_idx as usize,
            row_idx as usize,
            col_idx as usize,
            new_text,
        );
    }

    /// Called when the user confirms a cell edit (navigation away, Enter, etc.).
    /// Triggers a full re-parse and re-render so formatting spans are computed.
    pub(crate) fn handle_table_cell_confirm_edit(
        &self,
        line_idx: i32,
        _row_idx: i32,
        _col_idx: i32,
    ) {
        let line_idx = line_idx as usize;
        // The raw_lines are already updated by handle_table_cell_edited.
        // Now trigger full document sync to compute formatted spans.
        let result = {
            let mut lines = self.raw_lines.borrow_mut();
            TableEditViewModel::from_raw_lines(&lines, line_idx)
                .map(|model| model.apply_to_raw_lines(&mut lines))
        };
        match result {
            Some(Ok(_)) => self.sync_document(),
            Some(Err(e)) => self.toast(e),
            None => {}
        }
    }

    /// Insert a tab character into a table cell at the given cursor position.
    ///
    /// Unlike `apply_cell_edit`, this directly updates the Slint model's cell text
    /// so the TextInput reflects the change immediately — without triggering a full
    /// `sync_document()` that would drop PGML tags and reset cell focus.
    pub(crate) fn handle_table_cell_tab_inserted(
        &self,
        line_idx: i32,
        row_idx: i32,
        col_idx: i32,
        cursor_pos: i32,
    ) {
        let line_idx = line_idx as usize;
        let row = row_idx as usize;
        let col = col_idx as usize;
        let pos = cursor_pos as usize;

        // Step 1: Insert tab into raw_lines and get the new cell text
        let (apply_result, new_text) = {
            let mut lines = self.raw_lines.borrow_mut();
            let mut model = match TableEditViewModel::from_raw_lines(&lines, line_idx) {
                Some(m) => m,
                None => return,
            };
            let cell_text = match model.rows.get(row).and_then(|r| r.get(col)) {
                Some(t) => t.clone(),
                None => return,
            };
            if pos > cell_text.len() || !cell_text.is_char_boundary(pos) {
                return;
            }
            let (left, right) = cell_text.split_at(pos);
            let new_text = format!("{}\t{}", left, right);
            model.edit_cell(row, col, new_text.clone());
            // Why: 셀 안의 탭은 열 구분자와 충돌한다 → 저장 불가. 무음 변형 대신 오류로 알린다 (D5).
            (model.apply_to_raw_lines(&mut lines), new_text)
        };

        if let Err(e) = apply_result {
            self.toast(e);
            return; // apply_to_raw_lines 실패 시 raw_lines는 변경되지 않는다.
        }

        *self.is_dirty.borrow_mut() = true;
        // Why: 셀 내 탭 삽입도 raw_lines 변경 → 세대 전진으로 stale 캐시를 막는다 (S4-4).
        self.bump_version();
        self.push_history(None); // S4-5: 셀 단위 편집도 이력 대상

        // Step 2: Update document_text for file-save consistency
        if let Some(ui) = self.ui.upgrade() {
            let full = self.raw_lines.borrow().join("\n");
            ui.set_document_text(full.into());
        }

        // Step 3: Directly update the specific cell text in the Slint model,
        // so the TextInput shows the tab without a full re-render.
        use slint::Model;
        let line_data = self.lines_model.row_data(line_idx).unwrap_or_default();
        if line_data.table_rows.row_count() > row {
            let table_row = line_data.table_rows.row_data(row).unwrap_or_default();
            if table_row.cells.row_count() > col {
                let mut cell = table_row.cells.row_data(col).unwrap_or_default();
                cell.text = new_text.into();
                table_row.cells.set_row_data(col, cell);
            }
            line_data.table_rows.set_row_data(row, table_row);
        }
        self.lines_model.set_row_data(line_idx, line_data);
    }

    pub(crate) fn handle_table_title_edited(&self, line_idx: i32, new_title: &str) {
        let line_idx = line_idx as usize;
        let result = {
            let mut lines = self.raw_lines.borrow_mut();
            match TableEditViewModel::from_raw_lines(&lines, line_idx) {
                Some(mut model) => {
                    model.edit_title(new_title.to_string());
                    Some(model.apply_to_raw_lines(&mut lines))
                }
                None => None,
            }
        };
        match result {
            Some(Ok(_)) => {
                *self.is_dirty.borrow_mut() = true;
                // Why: 표 제목·행·열 변경도 사용자 편집 1스텝이다(MV-ED-14). 이력이 없으면 Undo 가
                //      표 구조 변경을 건너뛰고 표 밖의 직전 편집을 되돌린다. 인자 None = 병합 금지
                //      (구조 변경은 연속 타이핑이 아니다 — 500ms 창 안이라도 합치지 않는다).
                self.push_history(None);
                self.sync_document();
            }
            Some(Err(e)) => self.toast(e),
            None => {}
        }
    }

    pub(crate) fn handle_table_row_added(&self, line_idx: i32, row_idx: i32, num_cols: i32) {
        let line_idx = line_idx as usize;
        let result = {
            let mut lines = self.raw_lines.borrow_mut();
            match TableEditViewModel::from_raw_lines(&lines, line_idx) {
                Some(mut model) => {
                    // Why 분기가 필요한가: 빈 표(행 0개)에는 "after_row" 로 가리킬 행이 없다.
                    //   종전 `row_idx as usize` 는 -1 을 usize::MAX 로 만들어 add_row 의
                    //   `after_row >= len` 분기에 **우연히** 걸려 push 됐다 — 의도를 코드로 고정한다.
                    let after_row = if row_idx < 0 {
                        model.rows.len()
                    } else {
                        row_idx as usize
                    };
                    model.add_row(after_row, num_cols as usize);
                    Some(model.apply_to_raw_lines(&mut lines))
                }
                None => None,
            }
        };
        match result {
            Some(Ok(_)) => {
                *self.is_dirty.borrow_mut() = true;
                // Why: 표 제목·행·열 변경도 사용자 편집 1스텝이다(MV-ED-14). 이력이 없으면 Undo 가
                //      표 구조 변경을 건너뛰고 표 밖의 직전 편집을 되돌린다. 인자 None = 병합 금지
                //      (구조 변경은 연속 타이핑이 아니다 — 500ms 창 안이라도 합치지 않는다).
                self.push_history(None);
                self.sync_document();
            }
            Some(Err(e)) => self.toast(e),
            None => {}
        }
    }

    pub(crate) fn handle_table_col_added(&self, line_idx: i32, col_idx: i32) {
        let line_idx = line_idx as usize;
        let result = {
            let mut lines = self.raw_lines.borrow_mut();
            match TableEditViewModel::from_raw_lines(&lines, line_idx) {
                Some(mut model) => {
                    model.add_col(col_idx as usize);
                    Some(model.apply_to_raw_lines(&mut lines))
                }
                None => None,
            }
        };
        match result {
            Some(Ok(_)) => {
                *self.is_dirty.borrow_mut() = true;
                // Why: 표 제목·행·열 변경도 사용자 편집 1스텝이다(MV-ED-14). 이력이 없으면 Undo 가
                //      표 구조 변경을 건너뛰고 표 밖의 직전 편집을 되돌린다. 인자 None = 병합 금지
                //      (구조 변경은 연속 타이핑이 아니다 — 500ms 창 안이라도 합치지 않는다).
                self.push_history(None);
                self.sync_document();
            }
            Some(Err(e)) => self.toast(e),
            None => {}
        }
    }

    /// 표에서 지정한 행을 삭제한다 (MV-ED-15).
    ///
    /// Why 최소 1행을 유지하는가: 헤더 행까지 지우면 첫 데이터 행이 헤더로 승격되고 편집 중인
    ///      셀 좌표(`focused-row`/`focused-col`)가 다른 내용을 가리키게 된다. UI 버튼도 같은
    ///      조건(`rows.length > 1`)에서만 나타나므로 판정이 두 곳에서 어긋나지 않는다.
    /// Why `row_idx < 0` 을 먼저 거르는가: 표 밖에 포커스가 있을 때의 `focused-row` 는 -1 이고,
    ///      이를 `usize` 로 캐스팅하면 거대한 인덱스가 되어 경계 검사가 무의미해진다.
    pub(crate) fn handle_table_row_deleted(&self, line_idx: i32, row_idx: i32) {
        if row_idx < 0 {
            return;
        }
        let line_idx = line_idx as usize;
        let row_idx = row_idx as usize;
        let result = {
            let mut lines = self.raw_lines.borrow_mut();
            match TableEditViewModel::from_raw_lines(&lines, line_idx) {
                Some(mut model) if model.rows.len() > 1 && row_idx < model.rows.len() => {
                    model.delete_row(row_idx);
                    Some(model.apply_to_raw_lines(&mut lines))
                }
                // 최소 1행 유지 또는 범위 밖 — 변경하지 않는다(이력도 남기지 않는다).
                _ => None,
            }
        };
        match result {
            Some(Ok(_)) => {
                *self.is_dirty.borrow_mut() = true;
                // Why 이력 1스텝인가: 행 삭제는 구조 변경이고 Undo 가 유일한 복구 수단이다
                //      (MV-ED-14 와 같은 계약 · 병합 금지 → 인자 None).
                self.push_history(None);
                self.sync_document();
            }
            Some(Err(e)) => self.toast(e),
            None => {}
        }
    }

    /// 포커스된 표 셀에 인라인 서식을 **토글** 적용한다 (MV-RD-05).
    ///
    /// Why 표 구조 라인에 태그를 넣지 않는가: `[TL(표)]` 앞뒤를 `[B]…[/B]` 로 감싸면 렉서가
    ///      표 여는 태그를 라인 선두로 보지 못해 표가 사라지고, 남은 `[/TL]` 이 짝 없는 닫기
    ///      태그가 되어 **문서 전체가 파싱 오류**로 소실된다(수동 검증 MV-RD-05의 재현 경로).
    ///      셀 내용만 바꾸면 구조는 그대로여서 파싱이 깨지지 않는다.
    ///
    /// Why refresh_model 을 부르지 않는가: 표 편집 중 모델을 다시 만들면 셀 표시가 원문 태그를
    ///      잃어(clean text) 이어지는 타이핑이 태그를 지워 버린다 — 셀 편집 경로의 기존 계약과 같다.
    pub(crate) fn apply_tag_to_table_cell(&self, line_idx: usize, open_tag: &str, close_tag: &str) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let row = ui.get_active_table_row();
        let col = ui.get_active_table_col();
        if row < 0 || col < 0 {
            return;
        }
        let (row, col) = (row as usize, col as usize);

        let result = {
            let mut lines = self.raw_lines.borrow_mut();
            match TableEditViewModel::from_raw_lines(&lines, line_idx) {
                Some(mut model) => {
                    let Some(cell) = model.rows.get(row).and_then(|r| r.get(col)).cloned() else {
                        return;
                    };
                    let new_cell =
                        crate::handlers::edit::toggle_cell_format(&cell, open_tag, close_tag);
                    model.edit_cell(row, col, new_cell.clone());
                    Some((model.apply_to_raw_lines(&mut lines), new_cell))
                }
                None => None,
            }
        };
        let Some((apply_result, new_cell)) = result else {
            return;
        };
        // Why 원본 보존: 직렬화 실패 시 raw_lines 는 이미 무변경이다 (D5).
        if let Err(e) = apply_result {
            self.toast(e);
            return;
        }

        *self.is_dirty.borrow_mut() = true;
        self.bump_version();
        self.push_history(None); // 셀 서식도 이력 1스텝

        if let Some(ui) = self.ui.upgrade() {
            let full = self.raw_lines.borrow().join("\n");
            ui.set_document_text(full.into());

            // 포커스된 셀 TextInput 이 즉시 새 텍스트(태그 포함)를 보도록 모델 셀을 직접 갱신한다.
            use slint::Model;
            let line_data = self.lines_model.row_data(line_idx).unwrap_or_default();
            if line_data.table_rows.row_count() > row {
                let table_row = line_data.table_rows.row_data(row).unwrap_or_default();
                if table_row.cells.row_count() > col {
                    let mut cell = table_row.cells.row_data(col).unwrap_or_default();
                    cell.text = new_cell.into();
                    table_row.cells.set_row_data(col, cell);
                }
                line_data.table_rows.set_row_data(row, table_row);
            }
            self.lines_model.set_row_data(line_idx, line_data);
        }
    }

    pub(crate) fn handle_table_delete(&self, line_idx: i32) {
        let line_idx = line_idx as usize;
        let mut lines = self.raw_lines.borrow_mut();
        if line_idx >= lines.len() {
            return;
        }
        // Why: 종료 태그 별칭([/TBL]/[/TL]/[/TB]) 3종을 모두 인식 (WS2-a, ADR-004 G4).
        //      미발견 시 1줄만 지우면 본문·닫는 태그가 고아로 남으므로 삭제를 중단한다.
        let Some(end_idx) = find_table_end(&lines, line_idx) else {
            drop(lines);
            if let Some(ui) = self.ui.upgrade() {
                // i18n:S8 — 삭제 취소 사유 토스트 (S8-4)
                ui.set_toast_message(self.tr("toast.table_tag_missing").into());
                ui.set_show_toast(true);
            }
            return;
        };
        lines.drain(line_idx..=end_idx);
        if lines.is_empty() {
            lines.push(String::new());
        }
        drop(lines);
        *self.is_dirty.borrow_mut() = true;
        // Why: 표 삭제는 이력이 없으면 데이터 유실이 확정된다 — 본문·닫는 태그를 한 번에 지우는
        //      경로라 Undo 가 유일한 복구 수단이다(MV-ED-14 누락 계열).
        self.push_history(None);
        self.sync_document();
    }

    pub(crate) fn handle_insert_table(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let mut lines = self.raw_lines.borrow_mut();
            let current_line_idx = (ui.get_current_line() - 1) as usize;
            if current_line_idx <= lines.len() {
                let template = vec![
                    "[TBL]".to_string(),
                    "Header 1\tHeader 2".to_string(),
                    "Data 1\tData 2".to_string(),
                    "[/TBL]".to_string(),
                ];

                if current_line_idx < lines.len() && lines[current_line_idx].trim().is_empty() {
                    lines.splice(current_line_idx..current_line_idx + 1, template);
                } else {
                    let insert_pos = if current_line_idx >= lines.len() {
                        lines.len()
                    } else {
                        current_line_idx + 1
                    };
                    lines.splice(insert_pos..insert_pos, template);
                }
                drop(lines);
                *self.is_dirty.borrow_mut() = true;
                // Why: 표 삽입도 사용자 편집 1스텝이다(MV-ED-14) — 빈 줄 치환이든 삽입이든 결과는
                //      문서 변경이고 Undo 대상이다. 인자 None = 병합 금지.
                self.push_history(None);
                self.sync_document();
            }
        }
    }
}
