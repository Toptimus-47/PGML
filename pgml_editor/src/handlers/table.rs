//! 테이블 편집 핸들러.
//!
//! [`super::EditorHandlers`]에 메서드를 추가한다.

use crate::handlers::EditorHandlers;
use crate::table_editor::TableEditViewModel;

impl EditorHandlers {
    /// Apply a cell edit to raw_lines WITHOUT triggering a full re-render.
    /// This preserves raw PGML tags (e.g. [B]) during active editing.
    /// Call `handle_table_cell_confirm_edit` later to sync the document.
    fn apply_cell_edit(&self, line_idx: usize, row_idx: usize, col_idx: usize, new_text: &str) {
        let mut lines = self.raw_lines.borrow_mut();
        if let Some(mut model) = TableEditViewModel::from_raw_lines(&lines, line_idx) {
            model.edit_cell(row_idx, col_idx, new_text.to_string());
            model.apply_to_raw_lines(&mut lines);
            drop(lines);
            *self.is_dirty.borrow_mut() = true;
            // Update document_text so file-save sees the latest content,
            // but skip refresh_model() to avoid stripping PGML tags during editing.
            if let Some(ui) = self.ui.upgrade() {
                let full = self.raw_lines.borrow().join("\n");
                ui.set_document_text(full.into());
            }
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
        let mut lines = self.raw_lines.borrow_mut();
        if let Some(model) = TableEditViewModel::from_raw_lines(&lines, line_idx) {
            model.apply_to_raw_lines(&mut lines);
            drop(lines);
            self.sync_document();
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
        let new_text = {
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
            model.apply_to_raw_lines(&mut lines);
            new_text
        };

        *self.is_dirty.borrow_mut() = true;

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
        let mut lines = self.raw_lines.borrow_mut();
        if let Some(mut model) = TableEditViewModel::from_raw_lines(&lines, line_idx) {
            model.edit_title(new_title.to_string());
            model.apply_to_raw_lines(&mut lines);
            drop(lines);
            *self.is_dirty.borrow_mut() = true;
            self.sync_document();
        }
    }

    pub(crate) fn handle_table_row_added(&self, line_idx: i32, row_idx: i32, num_cols: i32) {
        let line_idx = line_idx as usize;
        let mut lines = self.raw_lines.borrow_mut();
        if let Some(mut model) = TableEditViewModel::from_raw_lines(&lines, line_idx) {
            model.add_row(row_idx as usize, num_cols as usize);
            model.apply_to_raw_lines(&mut lines);
            drop(lines);
            *self.is_dirty.borrow_mut() = true;
            self.sync_document();
        }
    }

    pub(crate) fn handle_table_col_added(&self, line_idx: i32, col_idx: i32) {
        let line_idx = line_idx as usize;
        let mut lines = self.raw_lines.borrow_mut();
        if let Some(mut model) = TableEditViewModel::from_raw_lines(&lines, line_idx) {
            model.add_col(col_idx as usize);
            model.apply_to_raw_lines(&mut lines);
            drop(lines);
            *self.is_dirty.borrow_mut() = true;
            self.sync_document();
        }
    }

    pub(crate) fn handle_table_delete(&self, line_idx: i32) {
        let line_idx = line_idx as usize;
        let mut lines = self.raw_lines.borrow_mut();
        if line_idx < lines.len() {
            let mut end_idx = line_idx;
            for i in line_idx..lines.len() {
                if lines[i].trim().to_uppercase().starts_with("[/TBL]") {
                    end_idx = i;
                    break;
                }
            }
            lines.drain(line_idx..=end_idx);
            if lines.is_empty() {
                lines.push(String::new());
            }
            drop(lines);
            *self.is_dirty.borrow_mut() = true;
            self.sync_document();
        }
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
