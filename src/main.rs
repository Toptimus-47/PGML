slint::include_modules!();

use pgml_editor::parser::lexer::Lexer;
use pgml_editor::parser::renderer::convert_pgml_to_rich_text_by_lines;
use pgml_editor::pdf_exporter::export_to_pdf;
use pgml_editor::table_editor::TableEditViewModel;
use slint::{Model, ModelRc, VecModel};
use std::rc::Rc;

#[tokio::main]
async fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;

    // Load preferences
    let prefs = pgml_editor::config::load_preferences();
    let initial_table_mode = match prefs.table_edit_mode {
        pgml_editor::config::TableEditMode::Wysiwyg => 0,
        pgml_editor::config::TableEditMode::Hybrid => 1,
        pgml_editor::config::TableEditMode::Text => 2,
    };
    ui.set_table_edit_mode(initial_table_mode);

    let ui_handle = ui.as_weak();

    // 초기 예제 데이터 적재 및 쪼개기
    let initial_text =
        std::fs::read_to_string("Documents/PGML_Specification.PGML").unwrap_or_default();
    ui.set_document_text(initial_text.clone().into());
    let mut raw_lines: Vec<String> = initial_text.lines().map(|s| s.to_string()).collect();
    if raw_lines.is_empty() {
        raw_lines.push(String::new());
    }

    // Slint Model 구성
    let lines_model = Rc::new(VecModel::from(Vec::<LineData>::new()));
    let lines_model_clone = lines_model.clone();

    // 동기화 및 프리뷰 파싱 공통 업데이트 헬퍼
    let update_all_lines = move |raw_lines: &[String]| {
        // 1. 전체 문맥 파싱을 위해 조인 수행
        let full_text = raw_lines.join("\n");
        let mut lexer = Lexer::new(&full_text);
        let tokens = lexer.tokenize();

        // 2. 전체 문맥을 관통하는 라인별 리치텍스트 생성
        let rich_lines = convert_pgml_to_rich_text_by_lines(&tokens);

        // 3. 모델 업데이트
        let current_len = lines_model_clone.row_count();
        for i in 0..raw_lines.len() {
            let raw = raw_lines[i].clone();
            let rich_info = rich_lines.get(i);
            let rich_text = rich_info.map(|x| x.rich_text.as_str()).unwrap_or("");
            let clean_text = rich_info.map(|x| x.clean_text.as_str()).unwrap_or("");
            let header_level = rich_info.map(|x| x.header_level).unwrap_or(0);
            let is_special = rich_info.map(|x| x.is_special).unwrap_or(false);
            let is_comment = rich_info.map(|x| x.is_comment).unwrap_or(false);
            let is_table_content = rich_info.map(|x| x.is_table_content).unwrap_or(false);
            let is_table_start = rich_info.map(|x| x.is_table_start).unwrap_or(false);
            let table_title = rich_info.map(|x| x.table_title.clone()).unwrap_or_default();

            let mut slint_table_rows: slint::SharedVector<TableRow> = Default::default();
            if let Some(r_info) = rich_info {
                for r in &r_info.table_rows {
                    let cells: slint::SharedVector<slint::SharedString> =
                        r.iter().map(|s| s.clone().into()).collect();
                    slint_table_rows.push(TableRow {
                        cells: Rc::new(VecModel::from(cells.to_vec())).into(),
                    });
                }
            }
            let slint_table_rows: ModelRc<TableRow> =
                Rc::new(VecModel::from(slint_table_rows.to_vec())).into();

            let mut slint_spans: slint::SharedVector<SpanData> = Default::default();
            if let Some(r_info) = rich_info {
                for span in &r_info.spans {
                    let slint_color = if span.has_color {
                        parse_color(&span.color)
                    } else {
                        slint::Color::default()
                    };
                    slint_spans.push(SpanData {
                        text: span.text.clone().into(),
                        bold: span.bold,
                        italic: span.italic,
                        underline: span.underline,
                        strikethrough: span.strikethrough,
                        has_color: span.has_color,
                        color: slint_color,
                    });
                }
            }
            let slint_spans_model: ModelRc<SpanData> =
                Rc::new(VecModel::from(slint_spans.to_vec())).into();

            let new_line_data = LineData {
                raw_text: raw.into(),
                rich_text: rich_text.into(),
                clean_text: clean_text.into(),
                spans: slint_spans_model,
                header_level,
                is_special,
                is_comment,
                is_table_content,
                is_table_start,
                is_code_start: rich_info.map(|x| x.is_code_start).unwrap_or(false),
                is_code_content: rich_info.map(|x| x.is_code_content).unwrap_or(false),
                is_hr: rich_info.map(|x| x.is_hr).unwrap_or(false),
                is_unordered_list: rich_info.map(|x| x.is_unordered_list).unwrap_or(false),
                is_ordered_list: rich_info.map(|x| x.is_ordered_list).unwrap_or(false),
                ordered_list_index: rich_info.map(|x| x.ordered_list_index).unwrap_or(0),
                is_blockquote: rich_info.map(|x| x.is_blockquote).unwrap_or(false),
                table_title: table_title.into(),
                table_rows: slint_table_rows,
                code_content: rich_info
                    .map(|x| x.code_content.clone())
                    .unwrap_or_default()
                    .into(),
            };

            if i < current_len {
                lines_model_clone.set_row_data(i, new_line_data);
            } else {
                lines_model_clone.push(new_line_data);
            }
        }

        // 각주 등이 추가되어 라인이 늘어난 경우 프리뷰 보충
        if rich_lines.len() > raw_lines.len() {
            for i in raw_lines.len()..rich_lines.len() {
                let rich_info = &rich_lines[i];

                let mut slint_tr_vec: Vec<TableRow> = Vec::new();
                for r in &rich_info.table_rows {
                    let cells: Vec<slint::SharedString> =
                        r.iter().map(|s| s.clone().into()).collect();
                    slint_tr_vec.push(TableRow {
                        cells: Rc::new(VecModel::from(cells)).into(),
                    });
                }
                let slint_table_rows: ModelRc<TableRow> =
                    Rc::new(VecModel::from(slint_tr_vec)).into();

                let mut slint_spans: slint::SharedVector<SpanData> = Default::default();
                for span in &rich_info.spans {
                    let slint_color = if span.has_color {
                        parse_color(&span.color)
                    } else {
                        slint::Color::default()
                    };
                    slint_spans.push(SpanData {
                        text: span.text.clone().into(),
                        bold: span.bold,
                        italic: span.italic,
                        underline: span.underline,
                        strikethrough: span.strikethrough,
                        has_color: span.has_color,
                        color: slint_color,
                    });
                }
                let slint_spans_model: ModelRc<SpanData> =
                    Rc::new(VecModel::from(slint_spans.to_vec())).into();

                let new_line_data = LineData {
                    raw_text: "".into(),
                    rich_text: rich_info.rich_text.clone().into(),
                    clean_text: rich_info.clean_text.clone().into(),
                    spans: slint_spans_model,
                    header_level: rich_info.header_level,
                    is_special: rich_info.is_special,
                    is_comment: rich_info.is_comment,
                    is_table_content: rich_info.is_table_content,
                    is_table_start: rich_info.is_table_start,
                    is_code_start: rich_info.is_code_start,
                    is_code_content: rich_info.is_code_content,
                    is_hr: rich_info.is_hr,
                    is_unordered_list: rich_info.is_unordered_list,
                    is_ordered_list: rich_info.is_ordered_list,
                    ordered_list_index: rich_info.ordered_list_index,
                    is_blockquote: rich_info.is_blockquote,
                    table_title: rich_info.table_title.clone().into(),
                    table_rows: slint_table_rows,
                    code_content: rich_info.code_content.clone().into(),
                };

                if i < current_len {
                    lines_model_clone.set_row_data(i, new_line_data);
                } else {
                    lines_model_clone.push(new_line_data);
                }
            }
        }

        // 추가 삭제된 길이 정리
        let final_len = std::cmp::max(raw_lines.len(), rich_lines.len());
        while lines_model_clone.row_count() > final_len {
            lines_model_clone.remove(lines_model_clone.row_count() - 1);
        }

        if let Some(handle) = ui_handle.upgrade() {
            handle.set_total_lines(raw_lines.len() as i32);
        }
    };

    // 초기 상태 로드
    update_all_lines(&raw_lines);
    ui.set_document_lines(ModelRc::from(lines_model.clone()));

    // 라인 편집 콜백 처리
    let raw_lines_rc = Rc::new(std::cell::RefCell::new(raw_lines));
    let raw_lines_rc_clone = raw_lines_rc.clone();
    let update_all_lines_clone = update_all_lines.clone();
    let ui_handle_clone = ui.as_weak();

    // Keep keyboard navigation out of table implementation rows in visual modes.
    let raw_lines_rc_navigation = raw_lines_rc.clone();
    let ui_handle_navigation = ui.as_weak();
    ui.on_line_navigation_requested(move |current_line, direction| {
        let Some(ui) = ui_handle_navigation.upgrade() else {
            return;
        };
        let lines = raw_lines_rc_navigation.borrow();
        if lines.is_empty() || direction == 0 {
            return;
        }

        let document_text = lines.join("\n");
        let mut lexer = Lexer::new(&document_text);
        let rendered_lines = convert_pgml_to_rich_text_by_lines(&lexer.tokenize());
        let step = if direction < 0 { -1isize } else { 1isize };
        let mut target = (current_line - 1) as isize + step;
        let table_source_mode = ui.get_table_edit_mode() == 2;

        while target >= 0 && (target as usize) < lines.len() {
            let is_table_content = rendered_lines
                .get(target as usize)
                .is_some_and(|line| line.is_table_content);
            if table_source_mode || !is_table_content {
                ui.set_current_line(target as i32 + 1);
                return;
            }
            target += step;
        }
    });

    ui.on_line_edited(move |idx, new_text| {
        let idx = idx as usize;
        let mut lines = raw_lines_rc_clone.borrow_mut();

        let new_lines_part: Vec<String> = new_text
            .to_string()
            .split('\n')
            .map(|s| s.to_string())
            .collect();
        let new_lines_part = if new_lines_part.is_empty() {
            vec![String::new()]
        } else {
            new_lines_part
        };

        if idx < lines.len() {
            lines.splice(idx..=idx, new_lines_part);
        } else {
            lines.extend(new_lines_part);
        }

        update_all_lines_clone(&lines);

        // 상위 document-text 도 내부 연동
        if let Some(handle) = ui_handle_clone.upgrade() {
            let full = lines.join("\n");
            handle.set_document_text(full.into());
        }
    });

    let raw_lines_rc_tab = raw_lines_rc.clone();
    let update_all_lines_tab = update_all_lines.clone();
    let ui_handle_tab = ui.as_weak();
    ui.on_insert_tab(move |idx, cursor_pos| {
        let idx = idx as usize;
        let mut lines = raw_lines_rc_tab.borrow_mut();
        if idx < lines.len() {
            let text = &lines[idx];
            let pos = cursor_pos as usize;
            if pos <= text.len() && text.is_char_boundary(pos) {
                let (left, right) = text.split_at(pos);
                let new_text = format!("{}\t{}", left, right);
                lines[idx] = new_text;
                update_all_lines_tab(&lines);
                if let Some(ui) = ui_handle_tab.upgrade() {
                    let full = lines.join("\n");
                    ui.set_document_text(full.into());
                    ui.set_restore_cursor_idx(idx as i32);
                    ui.set_restore_cursor_pos((pos + 1) as i32);
                }
            }
        }
    });

    // 툴바 버튼 콜백 처리 (글자 단위 속성 편집)
    let apply_tag_to_active_line = {
        let raw_lines_rc = raw_lines_rc.clone();
        let ui_handle = ui.as_weak();
        let update_all_lines = update_all_lines.clone();
        move |open_tag: &str, close_tag: &str| {
            if let Some(ui) = ui_handle.upgrade() {
                let current_line_idx = (ui.get_current_line() - 1) as usize;
                let mut lines = raw_lines_rc.borrow_mut();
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

                        // document_text 속성 업데이트
                        let full = lines.join("\n");
                        ui.set_document_text(full.into());

                        // 파싱 및 프리뷰 업데이트
                        update_all_lines(&lines);

                        // 커서 위치 재조정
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
    };

    let apply_bold = apply_tag_to_active_line.clone();
    ui.on_bold_requested(move || {
        apply_bold("[B]", "[/TC]");
    });

    let apply_italic = apply_tag_to_active_line.clone();
    ui.on_italic_requested(move || {
        apply_italic("[I]", "[/TC]");
    });

    let apply_underline = apply_tag_to_active_line.clone();
    ui.on_underline_requested(move || {
        apply_underline("[U]", "[/TC]");
    });

    let apply_link = apply_tag_to_active_line.clone();
    ui.on_link_requested(move || {
        apply_link("[L=https://]", "[/TC]");
    });

    let raw_lines_rc_cell = raw_lines_rc.clone();
    let update_all_lines_cell = update_all_lines.clone();
    let ui_handle_cell = ui.as_weak();
    ui.on_table_cell_edited(move |line_idx, row_idx, col_idx, new_text| {
        let line_idx = line_idx as usize;
        let mut lines = raw_lines_rc_cell.borrow_mut();
        if let Some(mut model) = TableEditViewModel::from_raw_lines(&lines, line_idx) {
            model.edit_cell(row_idx as usize, col_idx as usize, new_text.to_string());
            model.apply_to_raw_lines(&mut lines);
            update_all_lines_cell(&lines);
            if let Some(ui) = ui_handle_cell.upgrade() {
                let full = lines.join("\n");
                ui.set_document_text(full.into());
            }
        }
    });

    let raw_lines_rc_title = raw_lines_rc.clone();
    let update_all_lines_title = update_all_lines.clone();
    let ui_handle_title = ui.as_weak();
    ui.on_table_title_edited(move |line_idx, new_title| {
        let line_idx = line_idx as usize;
        let mut lines = raw_lines_rc_title.borrow_mut();
        if let Some(mut model) = TableEditViewModel::from_raw_lines(&lines, line_idx) {
            model.edit_title(new_title.to_string());
            model.apply_to_raw_lines(&mut lines);
            update_all_lines_title(&lines);
            if let Some(ui) = ui_handle_title.upgrade() {
                let full = lines.join("\n");
                ui.set_document_text(full.into());
            }
        }
    });

    let raw_lines_rc_row = raw_lines_rc.clone();
    let update_all_lines_row = update_all_lines.clone();
    let ui_handle_row = ui.as_weak();
    ui.on_table_row_added(move |line_idx, row_idx, num_cols| {
        let line_idx = line_idx as usize;
        let mut lines = raw_lines_rc_row.borrow_mut();
        if let Some(mut model) = TableEditViewModel::from_raw_lines(&lines, line_idx) {
            model.add_row(row_idx as usize, num_cols as usize);
            model.apply_to_raw_lines(&mut lines);
            update_all_lines_row(&lines);
            if let Some(ui) = ui_handle_row.upgrade() {
                let full = lines.join("\n");
                ui.set_document_text(full.into());
            }
        }
    });

    let raw_lines_rc_col = raw_lines_rc.clone();
    let update_all_lines_col = update_all_lines.clone();
    let ui_handle_col = ui.as_weak();
    ui.on_table_col_added(move |line_idx, col_idx| {
        let line_idx = line_idx as usize;
        let mut lines = raw_lines_rc_col.borrow_mut();
        if let Some(mut model) = TableEditViewModel::from_raw_lines(&lines, line_idx) {
            model.add_col(col_idx as usize);
            model.apply_to_raw_lines(&mut lines);
            update_all_lines_col(&lines);
            if let Some(ui) = ui_handle_col.upgrade() {
                let full = lines.join("\n");
                ui.set_document_text(full.into());
            }
        }
    });

    let raw_lines_rc_del = raw_lines_rc.clone();
    let update_all_lines_del = update_all_lines.clone();
    let ui_handle_del = ui.as_weak();
    ui.on_table_delete_requested(move |line_idx| {
        let line_idx = line_idx as usize;
        let mut lines = raw_lines_rc_del.borrow_mut();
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
            update_all_lines_del(&lines);
            if let Some(ui) = ui_handle_del.upgrade() {
                let full = lines.join("\n");
                ui.set_document_text(full.into());
            }
        }
    });

    let ui_handle = ui.as_weak();
    let raw_lines_rc_array = raw_lines_rc.clone();
    let update_all_lines_array = update_all_lines.clone();
    ui.on_array_requested(move || {
        if let Some(ui) = ui_handle.upgrade() {
            let mut lines = raw_lines_rc_array.borrow_mut();
            let current_line_idx = (ui.get_current_line() - 1) as usize;
            if current_line_idx <= lines.len() {
                let table_template = vec![
                    "[TBL]".to_string(),
                    "Header 1\tHeader 2".to_string(),
                    "Data 1\tData 2".to_string(),
                    "[/TBL]".to_string(),
                ];

                // 현재 줄이 비어있으면 해당 줄에 덮어쓰고 나머지는 밑으로, 그렇지 않으면 아래에 삽입
                if current_line_idx < lines.len() && lines[current_line_idx].trim().is_empty() {
                    lines.splice(current_line_idx..current_line_idx + 1, table_template);
                } else {
                    let insert_pos = if current_line_idx >= lines.len() {
                        lines.len()
                    } else {
                        current_line_idx + 1
                    };
                    lines.splice(insert_pos..insert_pos, table_template);
                }

                let full = lines.join("\n");
                ui.set_document_text(full.into());
                update_all_lines_array(&lines);
            }
        }
    });

    // ── 파일 제어 콜백 ───────────────────────────────────────────────────────────
    let ui_handle = ui.as_weak();
    let raw_lines_rc_new = raw_lines_rc.clone();
    let update_all_lines_new = update_all_lines.clone();
    ui.on_new_clicked(move || {
        if let Some(ui) = ui_handle.upgrade() {
            ui.set_file_name("Untitled.pgml".into());
            let mut lines = raw_lines_rc_new.borrow_mut();
            lines.clear();
            lines.push(String::new());
            ui.set_document_text("".into());
            update_all_lines_new(&lines);

            ui.set_toast_message("New document created".into());
            ui.set_show_toast(true);
        }
    });

    let ui_handle = ui.as_weak();
    let raw_lines_rc_open = raw_lines_rc.clone();
    let update_all_lines_open = update_all_lines.clone();
    ui.on_open_requested(move || {
        if let Some(ui) = ui_handle.upgrade() {
            if let Some(path) = rfd::FileDialog::new().pick_file() {
                match std::fs::read_to_string(&path) {
                    Ok(content) => {
                        let file_name = path
                            .file_name()
                            .and_then(|f| f.to_str())
                            .unwrap_or("Untitled.pgml");
                        ui.set_file_name(file_name.into());
                        ui.set_document_text(content.clone().into());

                        let mut lines = raw_lines_rc_open.borrow_mut();
                        lines.clear();
                        for line in content.split('\n') {
                            lines.push(line.to_string());
                        }
                        if lines.is_empty() {
                            lines.push(String::new());
                        }
                        update_all_lines_open(&lines);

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
    });

    let ui_handle = ui.as_weak();
    let raw_lines_rc_save = raw_lines_rc.clone();
    ui.on_save_requested(move || {
        if let Some(ui) = ui_handle.upgrade() {
            let file_name = ui.get_file_name().to_string();
            let content = raw_lines_rc_save.borrow().join("\n");
            match std::fs::write(&file_name, content) {
                Ok(_) => {
                    ui.set_toast_message(format!("Saved: {}", file_name).into());
                    ui.set_show_toast(true);
                }
                Err(e) => {
                    ui.set_toast_message(format!("Error saving: {}", e).into());
                    ui.set_show_toast(true);
                }
            }
        }
    });

    ui.on_table_edit_mode_changed(move |mode| {
        let mut prefs = pgml_editor::config::load_preferences();
        prefs.table_edit_mode = match mode {
            1 => pgml_editor::config::TableEditMode::Hybrid,
            2 => pgml_editor::config::TableEditMode::Text,
            _ => pgml_editor::config::TableEditMode::Wysiwyg,
        };
        pgml_editor::config::save_preferences(&prefs);
    });

    let ui_handle = ui.as_weak();
    let raw_lines_rc_save_as = raw_lines_rc.clone();
    ui.on_save_as_requested(move || {
        if let Some(ui) = ui_handle.upgrade() {
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(&ui.get_file_name().to_string())
                .save_file()
            {
                let content = raw_lines_rc_save_as.borrow().join("\n");
                match std::fs::write(&path, content) {
                    Ok(_) => {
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
    });

    let ui_handle = ui.as_weak();
    let raw_lines_rc_pdf = raw_lines_rc.clone();
    ui.on_export_pdf_requested(move || {
        if let Some(ui) = ui_handle.upgrade() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .set_file_name("output.pdf")
                .save_file()
            {
                let lines = raw_lines_rc_pdf.borrow().clone();
                match export_to_pdf(&lines, path.to_str().unwrap_or("output.pdf")) {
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
    });

    // ── 라인 편집 인터랙션 콜백 (Split/Merge) ────────────────────────────────────
    let ui_handle = ui.as_weak();
    let raw_lines_rc_split = raw_lines_rc.clone();
    let update_all_lines_split = update_all_lines.clone();
    ui.on_split_line(move |idx, cursor_offset| {
        if let Some(ui) = ui_handle.upgrade() {
            let idx = idx as usize;
            let cursor_offset = cursor_offset as usize;
            let mut lines = raw_lines_rc_split.borrow_mut();
            if idx < lines.len() {
                let current_text = lines[idx].clone();
                // char boundary 보정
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

                let full = lines.join("\n");
                ui.set_document_text(full.into());

                ui.set_current_line((idx + 2) as i32);
                ui.set_active_cursor_position(0);
                ui.set_active_selection_anchor(0);

                update_all_lines_split(&lines);
            }
        }
    });

    let ui_handle = ui.as_weak();
    let raw_lines_rc_merge = raw_lines_rc.clone();
    let update_all_lines_merge = update_all_lines.clone();
    ui.on_merge_line(move |idx| {
        if let Some(ui) = ui_handle.upgrade() {
            let idx = idx as usize;
            let mut lines = raw_lines_rc_merge.borrow_mut();
            if idx > 0 && idx < lines.len() {
                let current_text = lines[idx].clone();
                let prev_text = lines[idx - 1].clone();
                let prev_len = prev_text.len();

                lines[idx - 1] = format!("{}{}", prev_text, current_text);
                lines.remove(idx);

                let full = lines.join("\n");
                ui.set_document_text(full.into());

                ui.set_current_line(idx as i32);
                ui.set_active_cursor_position(prev_len as i32);
                ui.set_active_selection_anchor(prev_len as i32);

                update_all_lines_merge(&lines);
            }
        }
    });

    ui.run()
}

fn parse_color(c: &str) -> slint::Color {
    let c = c.trim().to_lowercase();
    if c.starts_with("rgb(") && c.ends_with(')') {
        let parts: Vec<&str> = c[4..c.len() - 1].split(',').collect();
        if parts.len() == 3 {
            let r = parts[0].trim().parse().unwrap_or(0);
            let g = parts[1].trim().parse().unwrap_or(0);
            let b = parts[2].trim().parse().unwrap_or(0);
            return slint::Color::from_argb_u8(255, r, g, b);
        }
    } else if c.starts_with('#') {
        if c.len() == 7 {
            if let Ok(r) = u8::from_str_radix(&c[1..3], 16) {
                if let Ok(g) = u8::from_str_radix(&c[3..5], 16) {
                    if let Ok(b) = u8::from_str_radix(&c[5..7], 16) {
                        return slint::Color::from_argb_u8(255, r, g, b);
                    }
                }
            }
        }
    } else {
        match c.as_str() {
            "red" => return slint::Color::from_argb_u8(255, 255, 0, 0),
            "green" => return slint::Color::from_argb_u8(255, 0, 255, 0),
            "blue" => return slint::Color::from_argb_u8(255, 0, 0, 255),
            "black" => return slint::Color::from_argb_u8(255, 0, 0, 0),
            "white" => return slint::Color::from_argb_u8(255, 255, 255, 255),
            "yellow" => return slint::Color::from_argb_u8(255, 255, 255, 0),
            "cyan" => return slint::Color::from_argb_u8(255, 0, 255, 255),
            "magenta" => return slint::Color::from_argb_u8(255, 255, 0, 255),
            _ => {}
        }
    }
    slint::Color::from_argb_u8(255, 0, 0, 0)
}
