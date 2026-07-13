import re

with open("src/main.rs", "r") as f:
    content = f.read()

# 1. ProcessedLine
content = content.replace("    pub code_content: String,\n}", "    pub code_content: String,\n    pub has_error: bool,\n    pub error_message: String,\n}")

# 2. Add imports
if "use std::cell::RefCell;" not in content:
    content = content.replace("use std::rc::Rc;\n", "use std::rc::Rc;\nuse std::cell::RefCell;\n")

# 3. Add to convert_pgml_to_rich_text_by_lines
# Replace all instances of `code_content: String::new(),` with `code_content: String::new(), has_error: false, error_message: String::new(),` inside `ProcessedLine { ... }` blocks.
content = re.sub(r'code_content:([^,]+),(\s*)\}', r'code_content:\1,\n\2    has_error: false,\n\2    error_message: String::new(),\n\2}', content)

# 4. Add check_lints and determine_active_spans
lints_and_spans = """
fn check_lints(lines: &[String]) -> std::collections::HashMap<usize, String> {
    let mut lints = std::collections::HashMap::new();
    let mut cd_start = None;
    let mut tbl_start = None;
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed == "[CD]" {
            if cd_start.is_some() {
                lints.insert(i, "Warning: Unclosed [CD] block found before new [CD]".into());
            }
            cd_start = Some(i);
        } else if trimmed == "[/CD]" {
            if cd_start.is_none() {
                lints.insert(i, "Warning: [/CD] without matching [CD]".into());
            }
            cd_start = None;
        } else if trimmed == "[TBL]" {
            if tbl_start.is_some() {
                lints.insert(i, "Warning: Unclosed [TBL] block found before new [TBL]".into());
            }
            tbl_start = Some(i);
        } else if trimmed == "[/TBL]" {
            if tbl_start.is_none() {
                lints.insert(i, "Warning: [/TBL] without matching [TBL]".into());
            }
            tbl_start = None;
        }
    }
    if let Some(idx) = cd_start {
        lints.insert(idx, "Warning: Unclosed [CD] block".into());
    }
    if let Some(idx) = tbl_start {
        lints.insert(idx, "Warning: Unclosed [TBL] block".into());
    }
    lints
}

fn determine_active_spans(raw_lines: &[String], current_line_idx: usize, byte_offset: usize) -> (bool, bool, bool, bool) {
    if current_line_idx >= raw_lines.len() {
        return (false, false, false, false);
    }
    let line_content = &raw_lines[current_line_idx];
    let offset = byte_offset.min(line_content.len());
    let substring = &line_content[..offset];
    let mut lexer = Lexer::new(substring);
    let mut tokens = Vec::new();
    while let Some(tok) = lexer.next_token() {
        tokens.push(tok);
    }
    let mut active_bold = false;
    let mut active_italic = false;
    let mut active_underline = false;
    let mut active_link = false;
    for tok in tokens {
        match tok {
            Token::SpanStart(attr) => {
                match attr {
                    SpanAttr::Bold => active_bold = true,
                    SpanAttr::Italic => active_italic = true,
                    SpanAttr::Underline => active_underline = true,
                    SpanAttr::Link(_) => active_link = true,
                    _ => {}
                }
            }
            Token::SpanEnd(attr) => {
                match attr {
                    SpanAttr::Bold => active_bold = false,
                    SpanAttr::Italic => active_italic = false,
                    SpanAttr::Underline => active_underline = false,
                    SpanAttr::Link(_) => active_link = false,
                    _ => {}
                }
            }
            Token::ClearSpans => {
                active_bold = false;
                active_italic = false;
                active_underline = false;
                active_link = false;
            }
            _ => {}
        }
    }
    (active_bold, active_italic, active_underline, active_link)
}
"""

if "fn check_lints" not in content:
    content = content.replace("fn main() {", lints_and_spans + "\nfn main() {")


# 5. update_all_lines and state integration
state_init = """
    let undo_stack = Rc::new(RefCell::new(Vec::<Vec<String>>::new()));
    let redo_stack = Rc::new(RefCell::new(Vec::<Vec<String>>::new()));
    let raw_lines_rc = Rc::new(RefCell::new(raw_lines));
"""

# Replace `let mut raw_lines = vec![` with `let raw_lines = vec![`
content = content.replace("let mut raw_lines = vec![", "let raw_lines = vec![")

# Before `let ui = MainWindow::new().unwrap();`, add state_init
content = content.replace("    let ui = MainWindow::new().unwrap();", state_init + "\n    let ui = MainWindow::new().unwrap();")

# Inject commit_history helper
commit_helper = """
    let commit_history = {
        let undo = undo_stack.clone();
        let redo = redo_stack.clone();
        let raw = raw_lines_rc.clone();
        move || {
            let current = raw.borrow().clone();
            undo.borrow_mut().push(current);
            redo.borrow_mut().clear();
        }
    };
"""
content = content.replace("    let ui_weak = ui.as_weak();", "    let ui_weak = ui.as_weak();\n" + commit_helper)

# The update_all_lines closure
update_lines_closure_old = """
    let update_all_lines = {
        let ui_weak = ui.as_weak();
        move |lines: &[String]| {
            if let Some(ui) = ui_weak.upgrade() {
                let text_lines = lines.iter().map(|s| s.as_str()).collect::<Vec<_>>();
                let mut tokens = Vec::new();
                for (i, t) in text_lines.iter().enumerate() {
                    let mut lexer = Lexer::new(t);
                    while let Some(tok) = lexer.next_token() {
                        tokens.push(tok);
                    }
                    if i < text_lines.len() - 1 {
                        tokens.push(Token::Newline);
                    }
                }
                
                let processed = convert_pgml_to_rich_text_by_lines(&tokens);
                let row_data: Vec<slint::LineData> = processed.into_iter().map(|p| {
                    let spans = slint::ModelRc::from(Rc::new(slint::VecModel::from(
                        p.spans.into_iter().map(|s| slint::SpanData {
                            text: s.text.into(),
                            bold: s.bold,
                            italic: s.italic,
                            underline: s.underline,
                            strikethrough: s.strikethrough,
                            has_color: s.has_color,
                            color: if s.has_color { slint::Color::from_argb_encoded(s.color.0) } else { slint::Color::from_argb_encoded(0) },
                        }).collect::<Vec<_>>()
                    )));
                    
                    let table_rows_model = slint::ModelRc::from(Rc::new(slint::VecModel::from(
                        p.table_rows.into_iter().map(|row| {
                            slint::components::table::TableRow {
                                cells: slint::ModelRc::from(Rc::new(slint::VecModel::from(
                                    row.into_iter().map(|s| s.into()).collect::<Vec<_>>()
                                ))),
                            }
                        }).collect::<Vec<_>>()
                    )));

                    slint::LineData {
                        raw_text: p.clean_text.into(),
                        clean_text: p.clean_text.into(),
                        rich_text: p.rich_text.into(),
                        spans,
                        header_level: p.header_level,
                        is_special: p.is_special,
                        is_comment: p.is_comment,
                        is_table_content: p.is_table_content,
                        is_table_start: p.is_table_start,
                        is_code_start: p.is_code_start,
                        is_code_content: p.is_code_content,
                        is_hr: p.is_hr,
                        table_title: p.table_title.into(),
                        table_rows: table_rows_model,
                        code_content: p.code_content.into(),
                    }
                }).collect();
                
                let model = Rc::new(VecModel::from(row_data));
                ui.set_document_lines(model.into());
                ui.set_total_lines(lines.len() as i32);
            }
        }
    };
"""

update_lines_closure_new = """
    let update_all_lines = {
        let ui_weak = ui.as_weak();
        move |lines: &[String]| {
            if let Some(ui) = ui_weak.upgrade() {
                let lints = check_lints(lines);
                let text_lines = lines.iter().map(|s| s.as_str()).collect::<Vec<_>>();
                let mut tokens = Vec::new();
                for (i, t) in text_lines.iter().enumerate() {
                    let mut lexer = Lexer::new(t);
                    while let Some(tok) = lexer.next_token() {
                        tokens.push(tok);
                    }
                    if i < text_lines.len() - 1 {
                        tokens.push(Token::Newline);
                    }
                }
                
                let mut processed = convert_pgml_to_rich_text_by_lines(&tokens);
                // Map lints to lines
                let mut current_line_idx = 0;
                for p in processed.iter_mut() {
                    if p.is_table_content { continue; } // skip sublines of tables
                    if let Some(err) = lints.get(&current_line_idx) {
                        p.has_error = true;
                        p.error_message = err.clone();
                    }
                    current_line_idx += 1;
                }
                
                let row_data: Vec<slint::LineData> = processed.into_iter().map(|p| {
                    let spans = slint::ModelRc::from(Rc::new(slint::VecModel::from(
                        p.spans.into_iter().map(|s| slint::SpanData {
                            text: s.text.into(),
                            bold: s.bold,
                            italic: s.italic,
                            underline: s.underline,
                            strikethrough: s.strikethrough,
                            has_color: s.has_color,
                            color: if s.has_color { slint::Color::from_argb_encoded(s.color.0) } else { slint::Color::from_argb_encoded(0) },
                        }).collect::<Vec<_>>()
                    )));
                    
                    let table_rows_model = slint::ModelRc::from(Rc::new(slint::VecModel::from(
                        p.table_rows.into_iter().map(|row| {
                            slint::components::table::TableRow {
                                cells: slint::ModelRc::from(Rc::new(slint::VecModel::from(
                                    row.into_iter().map(|s| s.into()).collect::<Vec<_>>()
                                ))),
                            }
                        }).collect::<Vec<_>>()
                    )));

                    slint::LineData {
                        raw_text: p.clean_text.into(),
                        clean_text: p.clean_text.into(),
                        rich_text: p.rich_text.into(),
                        spans,
                        header_level: p.header_level,
                        is_special: p.is_special,
                        is_comment: p.is_comment,
                        is_table_content: p.is_table_content,
                        is_table_start: p.is_table_start,
                        is_code_start: p.is_code_start,
                        is_code_content: p.is_code_content,
                        is_hr: p.is_hr,
                        table_title: p.table_title.into(),
                        table_rows: table_rows_model,
                        code_content: p.code_content.into(),
                        has_error: p.has_error,
                        error_message: p.error_message.into(),
                    }
                }).collect();
                
                let model = Rc::new(VecModel::from(row_data));
                ui.set_document_lines(model.into());
                ui.set_total_lines(lines.len() as i32);
            }
        }
    };
"""

content = content.replace(update_lines_closure_old, update_lines_closure_new)

# Inject Undo/Redo callbacks and cursor_moved
# Find "ui.on_line_edited({" and insert right before it
cursor_and_undo = """
    ui.on_cursor_moved({
        let raw_lines_rc = raw_lines_rc.clone();
        let ui_weak = ui.as_weak();
        move |idx, offset| {
            if let Some(ui) = ui_weak.upgrade() {
                let lines = raw_lines_rc.borrow();
                let (bold, italic, underline, link) = determine_active_spans(&lines, idx as usize, offset as usize);
                ui.set_active_span_bold(bold);
                ui.set_active_span_italic(italic);
                ui.set_active_span_underline(underline);
                ui.set_active_span_link(link);
            }
        }
    });

    ui.on_undo_requested({
        let undo_req_lines = undo_stack.clone();
        let redo_req_lines = redo_stack.clone();
        let raw = raw_lines_rc.clone();
        let update = update_all_lines.clone();
        move || {
            if let Some(prev) = undo_req_lines.borrow_mut().pop() {
                let current = raw.borrow().clone();
                redo_req_lines.borrow_mut().push(current);
                *raw.borrow_mut() = prev.clone();
                update(&prev);
            }
        }
    });

    ui.on_redo_requested({
        let undo_req_lines = undo_stack.clone();
        let redo_req_lines = redo_stack.clone();
        let raw = raw_lines_rc.clone();
        let update = update_all_lines.clone();
        move || {
            if let Some(next) = redo_req_lines.borrow_mut().pop() {
                let current = raw.borrow().clone();
                undo_req_lines.borrow_mut().push(current);
                *raw.borrow_mut() = next.clone();
                update(&next);
            }
        }
    });

"""
content = content.replace("    ui.on_line_edited({", cursor_and_undo + "    ui.on_line_edited({")

# In all ui.on_* that modify `raw_lines`, we need to change `&mut raw_lines` to `raw_lines_rc.borrow_mut()` and call `commit_history()`.
# To avoid missing any, I will write a small regex logic for that. Wait, we can just replace `raw_lines` with `raw_lines_rc.borrow_mut()`?
# Actually, the original callbacks capture `mut raw_lines`. They look like: `let mut raw_lines = raw_lines.clone();` -- wait, no, they don't capture `mut raw_lines`. 
# Let's write a python replacement for that.

with open("src/main.rs", "w") as f:
    f.write(content)

