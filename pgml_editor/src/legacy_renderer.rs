//! 레거시 토큰 기반 렌더러.
//!
//! **수정 금지.** 이 모듈은 이전 버전과의 호환성을 위해 보존된다.
//! 새 코드는 AST 기반 렌더러([`ui_renderer`](super::ui_renderer),
//! [`html_renderer`](super::html_renderer), [`markdown_renderer`](super::markdown_renderer),
//! [`pdf_renderer`](super::pdf_renderer))를 사용해야 한다.

use pgml::lexer::{Token, SpanAttr, ColorVal};
use crate::process_line::ProcessedLine;
use pgml::span::{CellData, SpanData};
use pgml::span::{escape_html, is_valid_html_color};

pub fn convert_pgml_to_rich_text_by_lines(tokens: &[Token]) -> Vec<ProcessedLine> {
    let mut lines_rich_text = Vec::new();
    let mut current_line_html = String::new();
    let mut current_line_plain = String::new();
    let mut current_header_level = 0;
    let mut last_was_header = false;
    let mut current_is_special = false;
    let mut current_is_comment = false;
    let mut current_spans: Vec<SpanData> = Vec::new();
    
    // (open_tag, close_tag) stack to accurately restore styles on new lines
    let mut tag_stack: Vec<(String, String)> = Vec::new();
    let mut in_table = false;
    let mut table_name: Option<String> = None;
    let mut table_rows: Vec<Vec<CellData>> = Vec::new();
    let mut current_row: Vec<CellData> = Vec::new();
    let mut in_footnote = false;
    let mut footnote_content = String::new();
    let mut footnote_param: Option<String> = None;
    let mut footnote_tag_stack: Vec<(String, String)> = Vec::new();
    let mut footnotes: Vec<(String, Option<String>)> = Vec::new();
    let mut in_code_block = false;
    let mut current_is_code_block = false;
    let mut current_is_hr = false;
    let mut current_is_unordered_list = false;
    let mut current_is_ordered_list = false;
    let mut current_is_blockquote = false;
    let mut ordered_list_counter = 0;

    for token in tokens {
        // 테이블 내부 격리 및 수집
        if in_table {
            match token {
                Token::TableClose => {
                    in_table = false;
                    
                    if !current_row.is_empty() {
                        table_rows.push(current_row.clone());
                        current_row.clear();
                    }

                    // 1st row: table start (is_table_start = true, table_rows = table_rows.clone())
                    lines_rich_text.push(ProcessedLine {
                        rich_text: String::new(),
                        clean_text: String::new(),
                        spans: Vec::new(),
                        header_level: 0,
                        is_special: true,
                        is_comment: false,
                        is_table_content: false,
                        is_table_start: true,
                        is_code_block: false,
                        is_code_start: false,
                        is_code_content: false,
                        is_hr: false,
                        table_title: table_name.clone().unwrap_or_default(),
                        table_rows: table_rows.clone(),
                        code_content: String::new(),
                        is_unordered_list: false,
                        is_ordered_list: false,
                        ordered_list_index: 0,
                        is_blockquote: false,
                    });

                    // Headers and Data rows (is_table_content = true)
                    for row in &table_rows {
                        let orig_row_text: String = row.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join("\t");
                        lines_rich_text.push(ProcessedLine {
                            rich_text: String::new(),
                            clean_text: orig_row_text.clone(),
                            spans: Vec::new(),
                            header_level: 0,
                            is_special: true,
                            is_comment: false,
                            is_table_content: true,
                            is_table_start: false,
                            is_code_block: false,
                            is_code_start: false,
                            is_code_content: false,
                            is_hr: false,
                            table_title: String::new(),
                            table_rows: Vec::new(),
                            code_content: String::new(),
                            is_unordered_list: false,
                            is_ordered_list: false,
                            ordered_list_index: 0,
                            is_blockquote: false,
                        });
                    }

                    // /TBL row (is_table_content = true)
                    lines_rich_text.push(ProcessedLine {
                        rich_text: String::new(),
                        clean_text: "[/TBL]".to_string(),
                        spans: Vec::new(),
                        header_level: 0,
                        is_special: true,
                        is_comment: false,
                        is_table_content: true,
                        is_table_start: false,
                        is_code_block: false,
                        is_code_start: false,
                        is_code_content: false,
                        is_hr: false,
                        table_title: String::new(),
                        table_rows: Vec::new(),
                        code_content: String::new(),
                        is_unordered_list: false,
                        is_ordered_list: false,
                        ordered_list_index: 0,
                        is_blockquote: false,
                    });

                    table_rows.clear();
                    table_name = None;
                    current_is_special = false;
                }
                Token::Text(s) => {
                    let parts: Vec<CellData> = s.split('\t')
                        .map(|x| CellData { text: x.trim().to_string(), spans: Vec::new() })
                        .collect();
                    if parts.len() > 1 {
                        current_row.extend(parts);
                    } else {
                        let space_parts: Vec<CellData> = s.split("    ")
                            .map(|x| CellData { text: x.trim().to_string(), spans: Vec::new() })
                            .collect();
                        current_row.extend(space_parts);
                    }
                }
                Token::Newline => {
                    if !current_row.is_empty() {
                        table_rows.push(current_row.clone());
                        current_row.clear();
                    }
                }
                _ => {}
            }
            continue;
        }

        // 각주 내부 격리 및 수집
        if in_footnote {
            match token {
                Token::FootnoteClose => {
                    while let Some((_, close_tag)) = footnote_tag_stack.pop() {
                        footnote_content.push_str(&close_tag);
                    }
                    footnotes.push((footnote_content.clone(), footnote_param.clone()));
                    in_footnote = false;
                }
                Token::SpanOpen(attrs) => {
                    for attr in attrs {
                        match attr {
                            SpanAttr::Bold => {
                                footnote_content.push_str("**");
                                footnote_tag_stack.push(("**".to_string(), "**".to_string()));
                            }
                            SpanAttr::Italic => {
                                footnote_content.push('*');
                                footnote_tag_stack.push(("*".to_string(), "*".to_string()));
                            }
                            SpanAttr::Underline => {
                                footnote_content.push_str("<u>");
                                footnote_tag_stack.push(("<u>".to_string(), "</u>".to_string()));
                            }
                            SpanAttr::Strikethrough => {
                                footnote_content.push_str("~~");
                                footnote_tag_stack.push(("~~".to_string(), "~~".to_string()));
                            }
                            SpanAttr::Highlight => {
                                footnote_content.push_str("<font color=\"#335737\"><u>");
                                footnote_tag_stack.push(("<font color=\"#335737\"><u>".to_string(), "</u></font>".to_string()));
                            }
                            SpanAttr::Color(color_val) => {
                                let color_str = match color_val {
                                    ColorVal::Named(s) => {
                                        if s.is_empty() {
                                            "black".to_string()
                                        } else {
                                            match s.to_lowercase().as_str() {
                                                "적" | "적색" | "빨강" | "빨간색" | "red" => "#C8102E".to_string(),
                                                "녹" | "녹색" | "초록" | "초록색" | "green" => "#00B140".to_string(),
                                                "청" | "청색" | "파랑" | "파란색" | "blue" => "#003DA5".to_string(),
                                                "흑" | "흑색" | "검정" | "검은색" | "black" => "#2D2926".to_string(),
                                                "백" | "백색" | "흰색" | "하얀색" | "white" => "#FFFFFF".to_string(),
                                                "황" | "황색" | "노랑" | "노란색" | "yellow" => "#FED100".to_string(),
                                                "청록" | "청록색" | "cyan" => "#00A3E0".to_string(),
                                                "자홍" | "자홍색" | "magenta" => "#E4007B".to_string(),
                                                "주황" | "주황색" | "orange" => "#FF6C2F".to_string(),
                                                "회색" | "grey" | "gray" => "#97999B".to_string(),
                                                "보라" | "보라색" | "purple" => "#5F4B8B".to_string(),
                                                other => other.to_string(),
                                            }
                                        }
                                    }
                                    ColorVal::Hex(s) => {
                                        if s == "#" {
                                            "black".to_string()
                                        } else {
                                            s.clone()
                                        }
                                    }
                                    ColorVal::Rgb(r, g, b) => format!("rgb({},{},{})", r, g, b),
                                    ColorVal::Cmyk(c, m, y, k) => {
                                        let r = (255.0 * (1.0 - (*c as f32) / 100.0) * (1.0 - (*k as f32) / 100.0)) as u8;
                                        let g = (255.0 * (1.0 - (*m as f32) / 100.0) * (1.0 - (*k as f32) / 100.0)) as u8;
                                        let b = (255.0 * (1.0 - (*y as f32) / 100.0) * (1.0 - (*k as f32) / 100.0)) as u8;
                                        format!("rgb({},{},{})", r, g, b)
                                    }
                                };
                                if is_valid_html_color(&color_str) {
                                    footnote_content.push_str(&format!("<font color='{}'>", color_str));
                                    footnote_tag_stack.push((format!("<font color='{}'>", color_str), "</font>".to_string()));
                                }
                            }
                            // AST v2 확장 variant. 이 렉서 파이프라인은 생성하지 않으므로 무시.
                            // (pgml-renderer-ui-001 등 렌더러 재작성 작업에서 처리 예정)
                            SpanAttr::FootnoteRef(_) | SpanAttr::Link(_) | SpanAttr::Image { .. } => {}
                        }
                    }
                }
                Token::SpanClose(opt_tag) => {
                    match opt_tag {
                        None => {
                            while let Some((_, close_tag)) = footnote_tag_stack.pop() {
                                footnote_content.push_str(&close_tag);
                            }
                        }
                        Some(tag) => {
                            let match_tag = match tag.as_str() {
                                "B" => "**",
                                "I" => "*",
                                "UL" => "</u>",
                                "CL" => "~~",
                                "HL" => "</u></font>",
                                _ => "</font>",
                            };
                            if let Some(pos) = footnote_tag_stack.iter().rposition(|(_, close)| close == match_tag) {
                                let mut to_restore = Vec::new();
                                for i in (pos..footnote_tag_stack.len()).rev() {
                                    footnote_content.push_str(&footnote_tag_stack[i].1);
                                    if i > pos {
                                        to_restore.push(footnote_tag_stack[i].clone());
                                    }
                                }
                                footnote_tag_stack.drain(pos..);
                                to_restore.reverse();
                                for (open_tag, close_tag) in to_restore {
                                    footnote_content.push_str(&open_tag);
                                    footnote_tag_stack.push((open_tag, close_tag));
                                }
                            }
                        }
                    }
                }
                Token::Text(s) => {
                    footnote_content.push_str(&escape_html(s, false));
                }
                Token::Newline => {
                    footnote_content.push(' ');
                }
                Token::SoftLineBreak => {
                    footnote_content.push_str("<br>");
                }
                _ => {}
            }
            continue;
        }

        match token {
            Token::HeaderOpen(level) => {
                current_header_level = *level as i32;
                last_was_header = true;
                let hash_prefix = "#".repeat(*level as usize) + " ";
                current_line_html.push_str(&hash_prefix);
                tag_stack.push(("".to_string(), "".to_string()));
            }
            Token::TableOpen(name) => {
                in_table = true;
                table_name = name.clone();
                last_was_header = false;
                current_is_special = true;
            }
            Token::FootnoteOpen(opt_param) => {
                in_footnote = true;
                footnote_param = opt_param.map(|s| s.to_string());
                footnote_content.clear();
                let fn_idx = footnotes.len() + 1;
                current_line_html.push_str(&format!("<sup>[{}]</sup>", fn_idx));
                last_was_header = false;
            }
            Token::HorizontalRule => {
                current_line_html.push_str("---");
                current_is_special = true;
                current_is_hr = true;
                last_was_header = false;
                ordered_list_counter = 0;
            }
            Token::UnorderedList => {
                current_is_unordered_list = true;
                current_is_special = true;
                last_was_header = false;
                ordered_list_counter = 0;
            }
            Token::OrderedList => {
                current_is_ordered_list = true;
                current_is_special = true;
                ordered_list_counter += 1;
                last_was_header = false;
            }
            Token::BlockQuote => {
                current_is_blockquote = true;
                current_is_special = true;
                last_was_header = false;
                ordered_list_counter = 0;
            }
            Token::CodeBlockOpen(_) => {
                in_code_block = true;
                current_is_code_block = true;
                last_was_header = false;
                current_is_special = true;
                ordered_list_counter = 0;
            }
            Token::CodeBlockClose => {
                in_code_block = false;
                current_is_code_block = false;
                last_was_header = false;
                current_is_special = false;
            }
            Token::SpanOpen(attrs) => {
                for attr in attrs {
                    match attr {
                        SpanAttr::Bold => {
                            current_line_html.push_str("**");
                            tag_stack.push(("**".to_string(), "**".to_string()));
                        }
                        SpanAttr::Italic => {
                            current_line_html.push('*');
                            tag_stack.push(("*".to_string(), "*".to_string()));
                        }
                        SpanAttr::Underline => {
                            current_line_html.push_str("<u>");
                            tag_stack.push(("<u>".to_string(), "</u>".to_string()));
                        }
                        SpanAttr::Strikethrough => {
                            current_line_html.push_str("~~");
                            tag_stack.push(("~~".to_string(), "~~".to_string()));
                        }
                        SpanAttr::Highlight => {
                            current_line_html.push_str("<font color=\"#335737\"><u>");
                            tag_stack.push(("<font color=\"#335737\"><u>".to_string(), "</u></font>".to_string()));
                        }
                        SpanAttr::Color(color_val) => {
                            let color_str = match color_val {
                                ColorVal::Named(s) => {
                                    if s.is_empty() {
                                        "black".to_string()
                                    } else {
                                        match s.to_lowercase().as_str() {
                                            "적" | "적색" | "빨강" | "빨간색" | "red" => "#C8102E".to_string(),
                                            "녹" | "녹색" | "초록" | "초록색" | "green" => "#00B140".to_string(),
                                            "청" | "청색" | "파랑" | "파란색" | "blue" => "#003DA5".to_string(),
                                            "흑" | "흑색" | "검정" | "검은색" | "black" => "#2D2926".to_string(),
                                            "백" | "백색" | "흰색" | "하얀색" | "white" => "#FFFFFF".to_string(),
                                            "황" | "황색" | "노랑" | "노란색" | "yellow" => "#FED100".to_string(),
                                            "청록" | "청록색" | "cyan" => "#00A3E0".to_string(),
                                            "자홍" | "자홍색" | "magenta" => "#E4007B".to_string(),
                                            "주황" | "주황색" | "orange" => "#FF6C2F".to_string(),
                                            "회색" | "grey" | "gray" => "#97999B".to_string(),
                                            "보라" | "보라색" | "purple" => "#5F4B8B".to_string(),
                                            other => other.to_string(),
                                        }
                                    }
                                }
                                ColorVal::Hex(s) => {
                                    if s == "#" {
                                        "black".to_string()
                                    } else {
                                        s.clone()
                                    }
                                }
                                ColorVal::Rgb(r, g, b) => format!("rgb({},{},{})", r, g, b),
                                ColorVal::Cmyk(c, m, y, k) => {
                                    let r = (255.0 * (1.0 - (*c as f32) / 100.0) * (1.0 - (*k as f32) / 100.0)) as u8;
                                    let g = (255.0 * (1.0 - (*m as f32) / 100.0) * (1.0 - (*k as f32) / 100.0)) as u8;
                                    let b = (255.0 * (1.0 - (*y as f32) / 100.0) * (1.0 - (*k as f32) / 100.0)) as u8;
                                    format!("rgb({},{},{})", r, g, b)
                                }
                            };
                            if is_valid_html_color(&color_str) {
                                current_line_html.push_str(&format!("<font color='{}'>", color_str));
                                tag_stack.push((format!("<font color='{}'>", color_str), "</font>".to_string()));
                            }
                        }
                        // AST v2 확장 variant. 이 렉서 파이프라인은 생성하지 않으므로 무시.
                        // (pgml-renderer-ui-001 등 렌더러 재작성 작업에서 처리 예정)
                        SpanAttr::FootnoteRef(_) | SpanAttr::Link(_) | SpanAttr::Image { .. } => {}
                    }
                }
                last_was_header = false;
            }
            Token::SpanClose(opt_tag) => {
                match opt_tag {
                    None => {
                        while let Some((_, close_tag)) = tag_stack.pop() {
                            current_line_html.push_str(&close_tag);
                        }
                    }
                    Some(tag) => {
                        let match_tag = match tag.as_str() {
                            "B" => "**",
                            "I" => "*",
                            "UL" => "</u>",
                            "CL" => "~~",
                            "HL" => "</u></font>",
                            _ => "</font>",
                        };
                        if let Some(pos) = tag_stack.iter().rposition(|(_, close)| close == match_tag) {
                            let mut to_restore = Vec::new();
                            for i in (pos..tag_stack.len()).rev() {
                                current_line_html.push_str(&tag_stack[i].1);
                                if i > pos {
                                    to_restore.push(tag_stack[i].clone());
                                }
                            }
                            tag_stack.drain(pos..);
                            to_restore.reverse();
                            for (open_tag, close_tag) in to_restore {
                                current_line_html.push_str(&open_tag);
                                tag_stack.push((open_tag, close_tag));
                            }
                        }
                    }
                }
                last_was_header = false;
            }
            Token::Escaped(c) => {
                let text_to_push = if last_was_header {
                    c.trim_start()
                } else {
                    c
                };
                current_line_html.push_str(&escape_html(text_to_push, in_code_block || in_table));
                current_line_plain.push_str(text_to_push);
                
                let bold = tag_stack.iter().any(|(_, close)| close == "**");
                let italic = tag_stack.iter().any(|(_, close)| close == "*");
                let underline = tag_stack.iter().any(|(_, close)| close == "</u>" || close == "</u></font>");
                let strikethrough = tag_stack.iter().any(|(_, close)| close == "~~");
                
                let mut has_color = false;
                let mut color = String::new();
                for (open, close) in tag_stack.iter().rev() {
                    if close == "</font>" || close == "</u></font>" {
                        if let Some(start) = open.find("color='") {
                            let color_str = &open[start + 7..];
                            if let Some(end) = color_str.find("'") {
                                let c = &color_str[..end];
                                has_color = true;
                                color = c.to_string();
                            }
                        }
                        break;
                    }
                }

                current_spans.push(SpanData {
                    text: text_to_push.into(),
                    bold,
                    italic,
                    underline,
                    strikethrough,
                    has_color,
                    color,
                });
                
                last_was_header = false;
            }
            Token::Text(s) => {
                let text_to_push = if last_was_header {
                    s.trim_start()
                } else {
                    s
                };
                current_line_html.push_str(&escape_html(text_to_push, in_code_block || in_table));
                current_line_plain.push_str(text_to_push);
                
                let bold = tag_stack.iter().any(|(_, close)| close == "**");
                let italic = tag_stack.iter().any(|(_, close)| close == "*");
                let underline = tag_stack.iter().any(|(_, close)| close == "</u>" || close == "</u></font>");
                let strikethrough = tag_stack.iter().any(|(_, close)| close == "~~");
                
                let mut has_color = false;
                let mut color = String::new();
                for (open, close) in tag_stack.iter().rev() {
                    if close == "</font>" || close == "</u></font>" {
                        if let Some(start) = open.find("color='") {
                            let color_str = &open[start + 7..];
                            if let Some(end) = color_str.find("'") {
                                let c = &color_str[..end];
                                has_color = true;
                                color = c.to_string();
                            }
                        }
                        break;
                    }
                }

                current_spans.push(SpanData {
                    text: text_to_push.into(),
                    bold,
                    italic,
                    underline,
                    strikethrough,
                    has_color,
                    color,
                });
                
                last_was_header = false;
            }
            Token::Newline => {
                let mut temp_close = String::new();
                for (_, close_tag) in tag_stack.iter().rev() {
                    temp_close.push_str(close_tag);
                }
                
                current_line_html.push_str(&temp_close);

                lines_rich_text.push(ProcessedLine {
                    rich_text: current_line_html.clone(),
                    clean_text: current_line_plain.trim().to_string(),
                    spans: current_spans.clone(),
                    header_level: current_header_level,
                    is_special: current_is_special || in_code_block,
                    is_comment: current_is_comment,
                    is_table_content: false,
                    is_table_start: false,
                    is_code_block: current_is_code_block || in_code_block,
                    is_code_start: false,
                    is_code_content: false,
                    is_hr: current_is_hr,
                    table_title: String::new(),
                    table_rows: Vec::new(),
                    code_content: String::new(),
                    is_unordered_list: current_is_unordered_list,
                    is_ordered_list: current_is_ordered_list,
                    ordered_list_index: if current_is_ordered_list { ordered_list_counter } else { 0 },
                    is_blockquote: current_is_blockquote,
                });
                
                if !current_is_ordered_list && !current_line_plain.trim().is_empty() {
                    ordered_list_counter = 0;
                } else if current_line_plain.trim().is_empty() {
                    ordered_list_counter = 0;
                }

                current_line_html.clear();
                current_line_plain.clear();
                current_spans.clear();
                current_header_level = 0;
                last_was_header = false;
                current_is_comment = false;
                current_is_hr = false;
                current_is_unordered_list = false;
                current_is_ordered_list = false;
                current_is_blockquote = false;
                if !in_code_block {
                    current_is_special = false;
                    current_is_code_block = false;
                }

                // 개행 후 임시 스타일 복원
                for (open_tag, _) in &tag_stack {
                    current_line_html.push_str(open_tag);
                }
            }
            Token::Comment(s) => {
                current_line_html.push_str(&format!("// {}", escape_html(s, false)));
                last_was_header = false;
                current_is_comment = true;
            }
            Token::SoftLineBreak => {
                current_line_html.push_str("<br>");
                last_was_header = false;
            }
            _ => {}
        }
    }

    while let Some((_, close_tag)) = tag_stack.pop() {
        current_line_html.push_str(&close_tag);
    }

    // EOF에서 in_table이 true라면, 수집된 테이블 내용을 일반 텍스트로 출력
    if in_table {
        if !current_row.is_empty() {
            table_rows.push(current_row.clone());
            current_row.clear();
        }
        if !table_rows.is_empty() {
            // 테이블 시작 마커를 일반 텍스트로 출력
            let table_start = match &table_name {
                Some(name) if !name.is_empty() => format!("[TBL({})]", name),
                _ => "[TBL]".to_string(),
            };
            lines_rich_text.push(ProcessedLine {
                rich_text: table_start.clone(),
                clean_text: table_start,
                spans: Vec::new(),
                header_level: 0,
                is_special: false,
                is_comment: false,
                is_table_content: false,
                is_table_start: false,
                is_code_block: false,
                is_code_start: false,
                is_code_content: false,
                is_hr: false,
                table_title: String::new(),
                table_rows: Vec::new(),
                code_content: String::new(),
                is_unordered_list: false,
                is_ordered_list: false,
                ordered_list_index: 0,
                is_blockquote: false,
            });

            // 각 행을 일반 텍스트로 출력
            for row in &table_rows {
                let row_text: String = row.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join("\t");
                lines_rich_text.push(ProcessedLine {
                    rich_text: row_text.clone(),
                    clean_text: row_text,
                    spans: Vec::new(),
                    header_level: 0,
                    is_special: false,
                    is_comment: false,
                    is_table_content: false,
                    is_table_start: false,
                    is_code_block: false,
                    is_code_start: false,
                    is_code_content: false,
                    is_hr: false,
                    table_title: String::new(),
                    table_rows: Vec::new(),
                    code_content: String::new(),
                    is_unordered_list: false,
                    is_ordered_list: false,
                    ordered_list_index: 0,
                    is_blockquote: false,
                });
            }

            table_rows.clear();
            _ = table_name.take();
        }
        // in_table과 table_name은 함수 종료 직전이므로 재할당 불필요
    }

    lines_rich_text.push(ProcessedLine {
        rich_text: String::new(),
        clean_text: String::new(),
        spans: Vec::new(),
        header_level: current_header_level,
        is_special: current_is_special || in_code_block,
        is_comment: current_is_comment,
        is_table_content: false,
        is_table_start: false,
        is_code_block: current_is_code_block || in_code_block,
        is_code_start: false,
        is_code_content: false,
        is_hr: current_is_hr,
        table_title: String::new(),
        table_rows: Vec::new(),
        code_content: String::new(),
        is_unordered_list: false,
        is_ordered_list: false,
        ordered_list_index: 0,
        is_blockquote: false,
    });

    // 각주 리스트 존재 시 맨 마지막 라인에 덧붙여 노출
    if !footnotes.is_empty() {
        let mut fn_list = String::new();
        fn_list.push_str("\n────────────────────────────────────────\n");
        for (i, (fn_text, fn_param)) in footnotes.iter().enumerate() {
            if let Some(param) = fn_param {
                fn_list.push_str(&format!(
                    "[{}] ({}) {}\n",
                    i + 1,
                    escape_html(param, false),
                    fn_text
                ));
            } else {
                fn_list.push_str(&format!(
                    "[{}] {}\n",
                    i + 1,
                    fn_text
                ));
            }
        }
        lines_rich_text.push(ProcessedLine {
            rich_text: fn_list.clone(),
            clean_text: fn_list,
            spans: Vec::new(),
            header_level: 0,
            is_special: true,
            is_comment: false,
            is_table_content: false,
            is_table_start: false,
            is_code_block: false,
            is_code_start: false,
            is_code_content: false,
            is_hr: false,
            table_title: String::new(),
            table_rows: Vec::new(),
            code_content: String::new(),
            is_unordered_list: false,
            is_ordered_list: false,
            ordered_list_index: 0,
            is_blockquote: false,
        });
    }

    // 포스트 프로세싱: 코드 블록 그룹화
    let mut code_start_idx: Option<usize> = None;
    for i in 0..lines_rich_text.len() {
        if lines_rich_text[i].is_code_block {
            if code_start_idx.is_none() {
                code_start_idx = Some(i);
                lines_rich_text[i].is_code_start = true;
            } else {
                lines_rich_text[i].is_code_content = true;
            }
        } else if let Some(start) = code_start_idx {
            let mut content = String::new();
            for j in start..i {
                let text = lines_rich_text[j].clean_text.trim();
                if text == "[CD]" || text == "[/CD]" {
                    continue;
                }
                content.push_str(&lines_rich_text[j].clean_text);
                if j < i - 1 {
                    content.push('\n');
                }
            }
            if content.ends_with('\n') {
                content.pop();
            }
            lines_rich_text[start].code_content = content;
            code_start_idx = None;
        }
    }
    if let Some(start) = code_start_idx {
        let mut content = String::new();
        for j in start..lines_rich_text.len() {
            let text = lines_rich_text[j].clean_text.trim();
            if text == "[CD]" || text == "[/CD]" {
                continue;
            }
            content.push_str(&lines_rich_text[j].clean_text);
            if j < lines_rich_text.len() - 1 {
                content.push('\n');
            }
        }
        if content.ends_with('\n') {
            content.pop();
        }
        lines_rich_text[start].code_content = content;
    }

    lines_rich_text
}

#[cfg(test)]
mod tests {
    use super::convert_pgml_to_rich_text_by_lines;
    use pgml::lexer::Lexer;

    #[test]
    fn table_lines_preserve_source_line_positions() {
        let source = "before\n[TL(Example)]\nhead\tvalue\nbody\tdata\n[/TL]\nafter";
        let mut lexer = Lexer::new(source);
        let lines = convert_pgml_to_rich_text_by_lines(&lexer.tokenize());

        assert!(lines[1].is_table_start);
        assert!(lines[2].is_table_content);
        assert!(lines[3].is_table_content);
        assert!(lines[4].is_table_content);
        assert_eq!(lines[1].table_title, "Example");
        assert_eq!(lines[1].table_rows.len(), 2);
    }
}
