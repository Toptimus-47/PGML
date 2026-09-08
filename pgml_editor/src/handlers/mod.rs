//! UI 콜백 핸들러 — [`EditorHandlers`]가 모든 공유 상태를 소유한다.
//!
//! # 모듈 구조
//!
//! - [`mod@edit`] — 라인 편집/스타일 적용 핸들러
//! - [`mod@file`] — 파일 저장/열기/내보내기 핸들러
//! - [`mod@table`] — 테이블 편집 핸들러

pub mod edit;
pub mod file;
pub mod table;

use std::cell::RefCell;
use std::rc::Rc;

use pgml::parse_pgml;
use crate::ui_renderer::UIRenderer;
use slint::{ComponentHandle, Model, ModelRc, VecModel, Weak};

use crate::{editor_adapter, LineData, MainWindow};

/// 에디터의 모든 UI 콜백과 공유 상태를 관리한다.
pub struct EditorHandlers {
    pub(crate) ui: Weak<MainWindow>,
    pub(crate) raw_lines: Rc<RefCell<Vec<String>>>,
    pub(crate) lines_model: Rc<VecModel<LineData>>,
    pub(crate) is_dirty: Rc<RefCell<bool>>,
}

impl EditorHandlers {
    /// 새 핸들러를 생성하고 초기 데이터를 로드한다.
    pub fn new(ui: &MainWindow, initial_lines: Vec<String>) -> Rc<Self> {
        let lines_model = Rc::new(VecModel::from(Vec::<LineData>::new()));
        let this = Rc::new(Self {
            ui: ui.as_weak(),
            raw_lines: Rc::new(RefCell::new(initial_lines)),
            lines_model,
            is_dirty: Rc::new(RefCell::new(false)),
        });

        // 초기 렌더링
        this.refresh_model();
        ui.set_document_lines(ModelRc::from(this.lines_model.clone()));

        this
    }

    /// raw_lines를 다시 파싱하고 Slint 모델을 갱신한다.
    pub(crate) fn refresh_model(&self) {
        let raw_lines = self.raw_lines.borrow();
        let full_text = raw_lines.join("\n");
        let doc = parse_pgml(&full_text)
            .unwrap_or_else(|_| pgml::ast::Document::new("".to_string()));
        let renderer = UIRenderer;
        let rich_lines = renderer.render_with_raw_lines(&doc, &raw_lines);

        // [Diagnostic] italic spans 확인
        for (i, line) in rich_lines.iter().enumerate() {
            for (j, span) in line.spans.iter().enumerate() {
                if span.italic {
                    eprintln!("[DIAG] Line {} Span {}: italic=true text='{}'", i, j, span.text);
                }
            }
        }

        let new_model = editor_adapter::document_to_line_model(&raw_lines, &rich_lines);
        let new_len = new_model.row_count();
        let current_len = self.lines_model.row_count();

        for i in 0..new_len {
            let new_data = new_model.row_data(i).unwrap_or_default();
            if i < current_len {
                self.lines_model.set_row_data(i, new_data);
            } else {
                self.lines_model.push(new_data);
            }
        }

        while self.lines_model.row_count() > new_len {
            self.lines_model.remove(self.lines_model.row_count() - 1);
        }

        if let Some(handle) = self.ui.upgrade() {
            handle.set_total_lines(raw_lines.len() as i32);
        }
    }

    /// raw_lines 변경 후 document_text와 모델을 동기화한다.
    pub(crate) fn sync_document(&self) {
        let raw_lines = self.raw_lines.borrow();
        let full = raw_lines.join("\n");
        drop(raw_lines);

        self.refresh_model();
        if let Some(ui) = self.ui.upgrade() {
            ui.set_document_text(full.into());
        }
    }

    /// "저장하시겠습니까?" 대화상자를 표시한다.
    pub(crate) fn confirm_save_if_dirty(&self) -> bool {
        if !*self.is_dirty.borrow() {
            return true;
        }
        let file_name = self
            .ui
            .upgrade()
            .map(|ui| ui.get_file_name().to_string())
            .unwrap_or_default();
        let result = rfd::MessageDialog::new()
            .set_title("PGML Editor")
            .set_description(&format!("Save changes to \"{}\" before continuing?", file_name))
            .set_buttons(rfd::MessageButtons::YesNoCancel)
            .show();
        match result {
            rfd::MessageDialogResult::Yes => {
                let is_untitled = file_name == "Untitled.pgml";
                if is_untitled {
                    self.handle_save_as();
                } else {
                    self.handle_save();
                }
                !*self.is_dirty.borrow()
            }
            rfd::MessageDialogResult::No => true,
            _ => false,
        }
    }

    // ── 콜백 등록 ─────────────────────────────────────────────────

    /// 모든 Slint 콜백을 등록한다. `self`의 Rc 참조를 클로저가 공유한다.
    pub fn register_callbacks(self: &Rc<Self>, ui: &MainWindow) {
        let this = self.clone();

        ui.on_line_edited({
            let this = this.clone();
            move |idx, new_text| this.handle_line_edited(idx, &new_text)
        });

        ui.on_line_navigation_requested({
            let this = this.clone();
            move |cl, dir| this.handle_line_navigation(cl, dir)
        });

        ui.on_insert_tab({
            let this = this.clone();
            move |idx, pos| this.handle_insert_tab(idx, pos)
        });

        // 툴바 스타일 버튼
        ui.on_bold_requested({
            let this = this.clone();
            move || this.apply_tag("[B]", "[/TC]")
        });
        ui.on_italic_requested({
            let this = this.clone();
            move || this.apply_tag("[I]", "[/TC]")
        });
        ui.on_underline_requested({
            let this = this.clone();
            move || this.apply_tag("[U]", "[/TC]")
        });
        ui.on_link_requested({
            let this = this.clone();
            move || this.apply_tag("[L=https://]", "[/TC]")
        });

        // 테이블 편집
        ui.on_table_cell_edited({
            let this = this.clone();
            move |li, ri, ci, txt| this.handle_table_cell_edited(li, ri, ci, &txt)
        });
        ui.on_table_cell_edit_confirmed({
            let this = this.clone();
            move |li, ri, ci| this.handle_table_cell_confirm_edit(li, ri, ci)
        });
        ui.on_table_cell_tab_inserted({
            let this = this.clone();
            move |li, ri, ci, pos| this.handle_table_cell_tab_inserted(li, ri, ci, pos)
        });
        ui.on_table_title_edited({
            let this = this.clone();
            move |li, t| this.handle_table_title_edited(li, &t)
        });
        ui.on_table_row_added({
            let this = this.clone();
            move |li, ri, nc| this.handle_table_row_added(li, ri, nc)
        });
        ui.on_table_col_added({
            let this = this.clone();
            move |li, ci| this.handle_table_col_added(li, ci)
        });
        ui.on_table_delete_requested({
            let this = this.clone();
            move |li| this.handle_table_delete(li)
        });
        ui.on_array_requested({
            let this = this.clone();
            move || this.handle_insert_table()
        });

        // 파일 제어
        ui.on_new_clicked({
            let this = this.clone();
            move || this.handle_new_document()
        });
        ui.on_open_requested({
            let this = this.clone();
            move || this.handle_open_file()
        });
        ui.on_save_requested({
            let this = this.clone();
            move || this.handle_save()
        });
        ui.on_save_as_requested({
            let this = this.clone();
            move || this.handle_save_as()
        });
        ui.on_export_pdf_requested({
            let this = this.clone();
            move || this.handle_export_pdf()
        });

        // 라인 편집 (Split/Merge)
        ui.on_split_line({
            let this = this.clone();
            move |idx, off| this.handle_split_line(idx, off)
        });
        ui.on_merge_line({
            let this = this.clone();
            move |idx| this.handle_merge_line(idx)
        });

        // 설정
        ui.on_table_edit_mode_changed({
            let this = this.clone();
            move |mode| {
                let mut prefs = crate::config::load_preferences();
                prefs.table_edit_mode = match mode {
                    1 => crate::config::TableEditMode::Hybrid,
                    2 => crate::config::TableEditMode::Text,
                    _ => crate::config::TableEditMode::Wysiwyg,
                };
                crate::config::save_preferences(&prefs);
                let _ = this;
            }
        });
    }

    /// 창 닫기 요청을 처리한다. dirty 상태면 저장 확인 대화상자를 표시한다.
    pub fn handle_close_requested(&self) -> bool {
        self.confirm_save_if_dirty()
    }
}
