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
    pub(crate) fn handle_table_cell_edited(&self, line_idx: i32, row_idx: i32, col_idx: i32, new_text: &str) {
        self.apply_cell_edit(line_idx as usize, row_idx as usize, col_idx as usize, new_text);
    }

    /// Called when the user confirms a cell edit (navigation away, Enter, etc.).
    /// Triggers a full re-parse and re-render so formatting spans are computed.
    pub(crate) fn handle_table_cell_confirm_edit(&self, line_idx: i32, _row_idx: i32, _col_idx: i32) {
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
    pub(crate) fn handle_table_cell_tab_inserted(&self, line_idx: i32, row_idx: i32, col_idx: i32, cursor_pos: i32) {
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
                    model.add_row(row_idx as usize, num_cols as usize);
                    Some(model.apply_to_raw_lines(&mut lines))
                }
                None => None,
            }
        };
        match result {
            Some(Ok(_)) => {
                *self.is_dirty.borrow_mut() = true;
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
                self.sync_document();
            }
            Some(Err(e)) => self.toast(e),
            None => {}
        }
    }

    pub(crate) fn handle_table_delete(&self, line_idx: i32) {
        let line_idx = line_idx as usize;
        let mut lines = self.raw_lines.borrow_mut();
        if line_idx >= lines.len() {
            return;
        }
        // Why: 종료 태그 별칭([/TBL]/[/TL]/[/TB]) 3종을 모두 인식 (WS2-a, G4).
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
                self.sync_document();
            }
        }
    }
}
