//! 라인 편집 및 스타일 적용 핸들러.
//!
//! [`super::EditorHandlers`]에 메서드를 추가한다.

use crate::handlers::EditorHandlers;

impl EditorHandlers {
    pub(crate) fn handle_line_edited(&self, idx: i32, new_text: &str) {
        let idx = idx as usize;
        let mut lines = self.raw_lines.borrow_mut();

        let parts: Vec<String> = new_text.split('\n').map(|s| s.to_string()).collect();
        let parts = if parts.is_empty() { vec![String::new()] } else { parts };

        if idx < lines.len() {
            lines.splice(idx..=idx, parts);
        } else {
            lines.extend(parts);
        }
        drop(lines);
        *self.is_dirty.borrow_mut() = true;
        self.sync_document();
    }

    pub(crate) fn handle_line_navigation(&self, current_line: i32, direction: i32) {
        let lines = self.raw_lines.borrow();
        if lines.is_empty() || direction == 0 {
            return;
        }

        let full_text = lines.join("\n");
        let doc = pgml::parse_pgml(&full_text)
            .unwrap_or_else(|_| pgml::ast::Document::new("".to_string()));
        let renderer = crate::ui_renderer::UIRenderer;
        let rendered = renderer.render_with_raw_lines(&doc, &lines);

        let step = if direction < 0 { -1isize } else { 1isize };
        let mut target = (current_line - 1) as isize + step;

        if let Some(ui) = self.ui.upgrade() {
            let table_source_mode = ui.get_table_edit_mode() == 2;
            while target >= 0 && (target as usize) < lines.len() {
                let info = rendered.get(target as usize);
                let is_table = info.is_some_and(|l| l.is_table_content);
                let is_special = info.is_some_and(|l| l.is_special);
                let is_table_start = info.is_some_and(|l| l.is_table_start);
                if table_source_mode || (!is_table && !is_special) || is_table_start {
                    if is_table_start {
                        ui.set_table_entry_direction(direction); // NEW: set entry direction before entering table
                    }
                    ui.set_current_line(target as i32 + 1);
                    return;
                }
                target += step;
            }
        }
    }

    pub(crate) fn handle_insert_tab(&self, idx: i32, cursor_pos: i32) {
        let idx = idx as usize;
        let mut lines = self.raw_lines.borrow_mut();
        if idx < lines.len() {
            let text = &lines[idx];
            let pos = cursor_pos as usize;
            if pos <= text.len() && text.is_char_boundary(pos) {
                let (left, right) = text.split_at(pos);
                lines[idx] = format!("{}\t{}", left, right);
                drop(lines);
                *self.is_dirty.borrow_mut() = true;
                self.refresh_model();
                if let Some(ui) = self.ui.upgrade() {
                    let full_restore = self.raw_lines.borrow().join("\n");
                    ui.set_document_text(full_restore.into());
                    ui.set_restore_cursor_idx(idx as i32);
                    ui.set_restore_cursor_pos((pos + 1) as i32);
                }
            }
        }
    }

    pub(crate) fn apply_tag(&self, open_tag: &str, close_tag: &str) {
        if let Some(ui) = self.ui.upgrade() {
            let current_line_idx = (ui.get_current_line() - 1) as usize;
            let mut lines = self.raw_lines.borrow_mut();
            if current_line_idx < lines.len() {
                let text = lines[current_line_idx].clone();
                let cursor = ui.get_active_cursor_position();
                let anchor = ui.get_active_selection_anchor();
                let start = std::cmp::min(cursor, anchor) as usize;
                let end = std::cmp::max(cursor, anchor) as usize;

                if start <= text.len()
                    && end <= text.len()
                    && start <= end
                    && text.is_char_boundary(start)
                    && text.is_char_boundary(end)
                {
                    let before = &text[..start];
                    let selected = &text[start..end];
                    let after = &text[end..];

                    let new_text = if start == end {
                        format!("{}{}{}{}", before, open_tag, close_tag, after)
                    } else {
                        format!("{}{}{}{}{}", before, open_tag, selected, close_tag, after)
                    };

                    lines[current_line_idx] = new_text;
                    drop(lines);
                    *self.is_dirty.borrow_mut() = true;
                    self.sync_document();

                    let new_cursor = if start == end {
                        (start + open_tag.len()) as i32
                    } else {
                        (end + open_tag.len() + close_tag.len()) as i32
                    };
                    ui.set_active_cursor_position(new_cursor);
                    ui.set_active_selection_anchor(new_cursor);
                }
            }
        }
    }

    pub(crate) fn handle_split_line(&self, idx: i32, cursor_offset: i32) {
        if let Some(ui) = self.ui.upgrade() {
            let idx = idx as usize;
            let cursor_offset = cursor_offset as usize;
            let mut lines = self.raw_lines.borrow_mut();
            if idx < lines.len() {
                let current_text = lines[idx].clone();
                let split_pos = if current_text.is_char_boundary(cursor_offset) {
                    cursor_offset
                } else {
                    let mut pos = cursor_offset;
                    while pos > 0 && !current_text.is_char_boundary(pos) {
                        pos -= 1;
                    }
                    pos
                };

                let (first, second) = current_text.split_at(split_pos);
                lines[idx] = first.to_string();
                lines.insert(idx + 1, second.to_string());
                drop(lines);
                *self.is_dirty.borrow_mut() = true;
                self.sync_document();

                ui.set_current_line((idx + 2) as i32);
                ui.set_active_cursor_position(0);
                ui.set_active_selection_anchor(0);
            }
        }
    }

    pub(crate) fn handle_merge_line(&self, idx: i32) {
        if let Some(ui) = self.ui.upgrade() {
            let idx = idx as usize;
            let mut lines = self.raw_lines.borrow_mut();
            if idx > 0 && idx < lines.len() {
                let current_text = lines[idx].clone();
                let prev_text = lines[idx - 1].clone();
                let prev_len = prev_text.len();

                lines[idx - 1] = format!("{}{}", prev_text, current_text);
                lines.remove(idx);
                drop(lines);
                *self.is_dirty.borrow_mut() = true;
                self.sync_document();

                ui.set_current_line(idx as i32);
                ui.set_active_cursor_position(prev_len as i32);
                ui.set_active_selection_anchor(prev_len as i32);
            }
        }
    }
}
