slint::include_modules!();

mod parser;
use parser::lexer::{Lexer, Token, SpanAttr, ColorVal};
use std::rc::Rc;
use slint::{VecModel, ModelRc};

fn convert_pgml_to_rich_text_by_lines(tokens: &[Token]) -> Vec<String> {
    let mut lines_rich_text = Vec::new();
    let mut current_line_html = String::new();
    
    let mut tag_stack: Vec<String> = Vec::new();
    let mut in_header = false;
    let mut in_table = false;
    let mut table_rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut in_footnote = false;
    let mut footnotes: Vec<String> = Vec::new();

    for token in tokens {
        // 테이블 내부 격리 및 수집
        if in_table {
            match token {
                Token::TableClose => {
                    in_table = false;
                    current_line_html.push_str("<font face=\"monospace\" color=\"#426745\">");
                    
                    let mut col_widths = Vec::new();
                    for row in &table_rows {
                        for (i, cell) in row.iter().enumerate() {
                            if i >= col_widths.len() {
                                col_widths.push(cell.len());
                            } else if cell.len() > col_widths[i] {
                                col_widths[i] = cell.len();
                            }
                        }
                    }

                    if !col_widths.is_empty() {
                        current_line_html.push_str("┌");
                        for (i, w) in col_widths.iter().enumerate() {
                            current_line_html.push_str(&"─".repeat(*w + 2));
                            if i < col_widths.len() - 1 {
                                current_line_html.push_str("┬");
                            }
                        }
                        current_line_html.push_str("┐<br>");

                        for (row_idx, row) in table_rows.iter().enumerate() {
                            current_line_html.push_str("│");
                            for (i, w) in col_widths.iter().enumerate() {
                                let cell_val = row.get(i).cloned().unwrap_or_default();
                                let pad = w - cell_val.len();
                                current_line_html.push_str(&format!(" {} {} │", cell_val, " ".repeat(pad)));
                            }
                            current_line_html.push_str("<br>");

                            if row_idx < table_rows.len() - 1 {
                                current_line_html.push_str("├");
                                for (i, w) in col_widths.iter().enumerate() {
                                    current_line_html.push_str(&"─".repeat(*w + 2));
                                    if i < col_widths.len() - 1 {
                                        current_line_html.push_str("┼");
                                    }
                                }
                                current_line_html.push_str("┤<br>");
                            }
                        }

                        current_line_html.push_str("└");
                        for (i, w) in col_widths.iter().enumerate() {
                            current_line_html.push_str(&"─".repeat(*w + 2));
                            if i < col_widths.len() - 1 {
                                current_line_html.push_str("┴");
                            }
                        }
                        current_line_html.push_str("┘");
                    }
                    current_line_html.push_str("</font>");
                    table_rows.clear();
                }
                Token::TableBodyOpen => {
                    current_row.clear();
                }
                Token::TableBodyClose => {
                    table_rows.push(current_row.clone());
                }
                Token::Text(s) => {
                    let parts: Vec<String> = s.split('\t')
                        .map(|x| x.trim().to_string())
                        .filter(|x| !x.is_empty())
                        .collect();
                    if !parts.is_empty() {
                        current_row.extend(parts);
                    } else {
                        let space_parts: Vec<String> = s.split("    ")
                            .map(|x| x.trim().to_string())
                            .filter(|x| !x.is_empty())
                            .collect();
                        current_row.extend(space_parts);
                    }
                }
                _ => {}
            }
            continue;
        }

        // 각주 내부 텍스트 수집
        if in_footnote {
            match token {
                Token::FootnoteClose => {
                    in_footnote = false;
                }
                Token::Text(s) => {
                    footnotes.push(s.clone());
                    let fn_idx = footnotes.len();
                    current_line_html.push_str(&format!("<sup>[{}]</sup>", fn_idx));
                }
                _ => {}
            }
            continue;
        }

        match token {
            Token::HeaderOpen(level) => {
                if in_header {
                    current_line_html.push_str("</font></b></p>");
                }
                let font_size = match level {
                    1 => "6",
                    2 => "5",
                    3 => "4",
                    _ => "3",
                };
                // 제목([H1])도 일반 정렬 적용
                if *level == 1 {
                    current_line_html.push_str("<p><b><font size=\"6\">");
                } else {
                    current_line_html.push_str(&format!("<p><b><font size=\"{}\">", font_size));
                }
                in_header = true;
            }
            Token::TableOpen => {
                in_table = true;
            }
            Token::FootnoteOpen(_) => {
                in_footnote = true;
            }
            Token::HorizontalRule => {
                current_line_html.push_str("<font color=\"#c2c8be\">────────────────────────────────────────</font>");
            }
            Token::SpanOpen(attrs) => {
                for attr in attrs {
                    match attr {
                        SpanAttr::Bold => {
                            current_line_html.push_str("<b>");
                            tag_stack.push("</b>".to_string());
                        }
                        SpanAttr::Italic => {
                            current_line_html.push_str("<i>");
                            tag_stack.push("</i>".to_string());
                        }
                        SpanAttr::Underline => {
                            current_line_html.push_str("<u>");
                            tag_stack.push("</u>".to_string());
                        }
                        SpanAttr::Strikethrough => {
                            current_line_html.push_str("<s>");
                            tag_stack.push("</s>".to_string());
                        }
                        SpanAttr::Highlight => {
                            current_line_html.push_str("<font color=\"#335737\"><u>");
                            tag_stack.push("</u></font>".to_string());
                        }
                        SpanAttr::Color(color_val) => {
                            let color_str = match color_val {
                                ColorVal::Named(s) => s.to_lowercase(),
                                ColorVal::Hex(s) => s.clone(),
                                ColorVal::Rgb(r, g, b) => format!("rgb({},{},{})", r, g, b),
                                ColorVal::Cmyk(c, m, y, k) => {
                                    let r = (255.0 * (1.0 - (*c as f32) / 100.0) * (1.0 - (*k as f32) / 100.0)) as u8;
                                    let g = (255.0 * (1.0 - (*m as f32) / 100.0) * (1.0 - (*k as f32) / 100.0)) as u8;
                                    let b = (255.0 * (1.0 - (*y as f32) / 100.0) * (1.0 - (*k as f32) / 100.0)) as u8;
                                    format!("rgb({},{},{})", r, g, b)
                                }
                            };
                            current_line_html.push_str(&format!("<font color=\"{}\">", color_str));
                            tag_stack.push("</font>".to_string());
                        }
                    }
                }
            }
            Token::SpanClose(opt_tag) => {
                match opt_tag {
                    None => {
                        while let Some(close_tag) = tag_stack.pop() {
                            current_line_html.push_str(&close_tag);
                        }
                    }
                    Some(tag) => {
                        let match_tag = match tag.as_str() {
                            "B" => "</b>",
                            "I" => "</i>",
                            "UL" => "</u>",
                            "CL" => "</s>",
                            "HL" => "</u></font>",
                            _ => "</font>",
                        };
                        if let Some(pos) = tag_stack.iter().rposition(|x| x == match_tag) {
                            for i in (pos..tag_stack.len()).rev() {
                                current_line_html.push_str(&tag_stack[i]);
                            }
                            tag_stack.drain(pos..);
                        }
                    }
                }
            }
            Token::Text(s) => {
                current_line_html.push_str(s);
            }
            Token::Newline => {
                let mut temp_close = String::new();
                for close_tag in tag_stack.iter().rev() {
                    temp_close.push_str(close_tag);
                }
                
                if in_header {
                    current_line_html.push_str("</font></b></p>");
                    in_header = false;
                } else {
                    current_line_html.push_str(&temp_close);
                }

                lines_rich_text.push(current_line_html.clone());
                current_line_html.clear();

                // 개행 후 임시 스타일 복원
                if !in_header {
                    for close_tag in &tag_stack {
                        let open_tag = match close_tag.as_str() {
                            "</b>" => "<b>".to_string(),
                            "</i>" => "<i>".to_string(),
                            "</u>" => "<u>".to_string(),
                            "</s>" => "<s>".to_string(),
                            "</u></font>" => "<font color=\"#335737\"><u>".to_string(),
                            "</font>" => "<font color=\"#1a1c19\">".to_string(),
                            _ => "".to_string(),
                        };
                        current_line_html.push_str(&open_tag);
                    }
                }
            }
            Token::Comment(s) => {
                current_line_html.push_str(&format!("<font color=\"#727970\"><i>// {}</i></font>", s));
            }
            Token::SoftLineBreak => {
                current_line_html.push_str("<br>");
            }
            _ => {}
        }
    }

    if in_header {
        current_line_html.push_str("</font></b></p>");
    }
    while let Some(close_tag) = tag_stack.pop() {
        current_line_html.push_str(&close_tag);
    }
    lines_rich_text.push(current_line_html);

    // 각주 리스트 존재 시 맨 마지막 라인에 덧붙여 노출
    if !footnotes.is_empty() {
        let mut fn_list = String::new();
        fn_list.push_str("<br><font color=\"#727970\">────────────────────────────────────────</font><br>");
        for (i, fn_text) in footnotes.iter().enumerate() {
            fn_list.push_str(&format!("<font size=\"3\" color=\"#424941\">[{}] {}</font><br>", i + 1, fn_text));
        }
        lines_rich_text.push(fn_list);
    }

    // Slint Text 렌더러가 리치텍스트를 인식하도록 <html>...</html> 로 완벽히 감쌈
    lines_rich_text.into_iter().map(|s| {
        let trimmed = s.trim();
        if trimmed.starts_with("<html>") && trimmed.ends_with("</html>") {
            s
        } else if trimmed.starts_with("<html>") {
            format!("{}</html>", s)
        } else {
            format!("<html>{}</html>", s)
        }
    }).collect()
}

#[tokio::main]
async fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let ui_handle = ui.as_weak();

    // 초기 예제 데이터 적재 및 쪼개기
    let initial_text = ui.get_document_text().to_string();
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
        lines_model_clone.set_vec(Vec::new());
        for i in 0..raw_lines.len() {
            let raw = raw_lines[i].clone();
            let rich = rich_lines.get(i).cloned().unwrap_or_default();
            lines_model_clone.push(LineData {
                raw_text: raw.into(),
                rich_text: rich.into(),
            });
        }

        // 각주 등이 추가되어 라인이 늘어난 경우 프리뷰 보충
        if rich_lines.len() > raw_lines.len() {
            for i in raw_lines.len()..rich_lines.len() {
                lines_model_clone.push(LineData {
                    raw_text: "".into(),
                    rich_text: rich_lines[i].clone().into(),
                });
            }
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

    ui.on_line_edited(move |idx, new_text| {
        let idx = idx as usize;
        let mut lines = raw_lines_rc_clone.borrow_mut();
        if idx < lines.len() {
            lines[idx] = new_text.to_string();
        }
        update_all_lines_clone(&lines);

        // 상위 document-text 도 내부 연동
        if let Some(handle) = ui_handle_clone.upgrade() {
            let full = lines.join("\n");
            handle.set_document_text(full.into());
        }
    });

    ui.run()
}
