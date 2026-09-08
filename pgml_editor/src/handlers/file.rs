//! 파일 저장/열기/내보내기 핸들러.
//!
//! [`super::EditorHandlers`]에 메서드를 추가한다.

use crate::handlers::EditorHandlers;

impl EditorHandlers {
    pub(crate) fn handle_new_document(&self) {
        if !self.confirm_save_if_dirty() {
            return;
        }
        if let Some(ui) = self.ui.upgrade() {
            ui.set_file_name("Untitled.pgml".into());
            let mut lines = self.raw_lines.borrow_mut();
            lines.clear();
            lines.push(String::new());
            drop(lines);
            *self.is_dirty.borrow_mut() = false;
            self.sync_document();
            ui.set_toast_message("New document created".into());
            ui.set_show_toast(true);
        }
    }

    pub(crate) fn handle_open_file(&self) {
        if !self.confirm_save_if_dirty() {
            return;
        }
        if let Some(ui) = self.ui.upgrade()
            && let Some(path) = rfd::FileDialog::new().pick_file()
        {
            match std::fs::read_to_string(&path) {
                Ok(content) => {
                    *self.is_dirty.borrow_mut() = false;
                    let file_name = path
                        .file_name()
                        .and_then(|f| f.to_str())
                        .unwrap_or("Untitled.pgml");
                    ui.set_file_name(file_name.into());
                    ui.set_document_text(content.clone().into());

                    let mut lines = self.raw_lines.borrow_mut();
                    lines.clear();
                    for line in content.split('\n') {
                        lines.push(line.to_string());
                    }
                    if lines.is_empty() {
                        lines.push(String::new());
                    }
                    drop(lines);
                    self.sync_document();
                    ui.set_toast_message("File loaded successfully".into());
                    ui.set_show_toast(true);
                }
                Err(e) => {
                    ui.set_toast_message(format!("Error loading file: {}", e).into());
                    ui.set_show_toast(true);
                }
            }
        }
    }

    pub(crate) fn handle_save(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let file_name = ui.get_file_name().to_string();
            let content = self.raw_lines.borrow().join("\n");
            match std::fs::write(&file_name, content) {
                Ok(_) => {
                    *self.is_dirty.borrow_mut() = false;
                    ui.set_toast_message(format!("Saved: {}", file_name).into());
                    ui.set_show_toast(true);
                }
                Err(e) => {
                    ui.set_toast_message(format!("Error saving: {}", e).into());
                    ui.set_show_toast(true);
                }
            }
        }
    }

    pub(crate) fn handle_save_as(&self) {
        if let Some(ui) = self.ui.upgrade()
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name(ui.get_file_name().to_string())
                .save_file()
        {
            let content = self.raw_lines.borrow().join("\n");
            match std::fs::write(&path, content) {
                Ok(_) => {
                    *self.is_dirty.borrow_mut() = false;
                    let file_name = path
                        .file_name()
                        .and_then(|f| f.to_str())
                        .unwrap_or("Untitled.pgml");
                    ui.set_file_name(file_name.into());
                    ui.set_toast_message("Saved as new file".into());
                    ui.set_show_toast(true);
                }
                Err(e) => {
                    ui.set_toast_message(format!("Error saving: {}", e).into());
                    ui.set_show_toast(true);
                }
            }
        }
    }

    pub(crate) fn handle_export_pdf(&self) {
        if let Some(ui) = self.ui.upgrade()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .set_file_name("output.pdf")
                .save_file()
        {
            let lines = self.raw_lines.borrow().clone();
            match crate::pdf_exporter::export_to_pdf(&lines, path.to_str().unwrap_or("output.pdf")) {
                Ok(_) => {
                    ui.set_toast_message("PDF exported successfully".into());
                    ui.set_show_toast(true);
                }
                Err(e) => {
                    ui.set_toast_message(format!("Error exporting PDF: {}", e).into());
                    ui.set_show_toast(true);
                }
            }
        }
    }
}
