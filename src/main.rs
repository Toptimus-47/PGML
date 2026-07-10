slint::include_modules!();

mod parser;
use parser::lexer::{Lexer, Token, SpanAttr, ColorVal};
use std::rc::Rc;
use slint::{Model, ModelRc, VecModel};



fn escape_html(s: &str, _in_code: bool) -> String {
    let mut out = String::with_capacity(s.len() + 10);
    for c in s.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            _ => out.push(c),
        }
    }
    out
}

fn is_valid_html_color(c: &str) -> bool {
    let c = c.to_lowercase();
    if c.starts_with('#') {
        c.len() == 4 || c.len() == 7
    } else {
        matches!(c.as_str(), 
            "black" | "silver" | "gray" | "white" | "maroon" | "red" | "purple" | "fuchsia" | "green" | "lime" | "olive" | "yellow" | "navy" | "blue" | "teal" | "aqua" | "orange" | "aliceblue" | "antiquewhite" | "aquamarine" | "azure" | "beige" | "bisque" | "blanchedalmond" | "blueviolet" | "brown" | "burlywood" | "cadetblue" | "chartreuse" | "chocolate" | "coral" | "cornflowerblue" | "cornsilk" | "crimson" | "cyan" | "darkblue" | "darkcyan" | "darkgoldenrod" | "darkgray" | "darkgreen" | "darkgrey" | "darkkhaki" | "darkmagenta" | "darkolivegreen" | "darkorange" | "darkorchid" | "darkred" | "darksalmon" | "darkseagreen" | "darkslateblue" | "darkslategray" | "darkslategrey" | "darkturquoise" | "darkviolet" | "deeppink" | "deepskyblue" | "dimgray" | "dimgrey" | "dodgerblue" | "firebrick" | "floralwhite" | "forestgreen" | "gainsboro" | "ghostwhite" | "gold" | "goldenrod" | "greenyellow" | "grey" | "honeydew" | "hotpink" | "indianred" | "indigo" | "ivory" | "khaki" | "lavender" | "lavenderblush" | "lawngreen" | "lemonchiffon" | "lightblue" | "lightcoral" | "lightcyan" | "lightgoldenrodyellow" | "lightgray" | "lightgreen" | "lightgrey" | "lightpink" | "lightsalmon" | "lightseagreen" | "lightskyblue" | "lightslategray" | "lightslategrey" | "lightsteelblue" | "lightyellow" | "magenta" | "mediumaquamarine" | "mediumblue" | "mediumorchid" | "mediumpurple" | "mediumseagreen" | "mediumslateblue" | "mediumspringgreen" | "mediumturquoise" | "mediumvioletred" | "midnightblue" | "mintcream" | "mistyrose" | "moccasin" | "navajowhite" | "oldlace" | "olivedrab" | "orangered" | "orchid" | "palegoldenrod" | "palegreen" | "paleturquoise" | "palevioletred" | "papayawhip" | "peachpuff" | "peru" | "pink" | "plum" | "powderblue" | "rosybrown" | "royalblue" | "saddlebrown" | "salmon" | "sandybrown" | "seagreen" | "seashell" | "sienna" | "skyblue" | "snow" | "springgreen" | "steelblue" | "tan" | "thistle" | "tomato" | "turquoise" | "violet" | "wheat" | "whitesmoke" | "yellowgreen"
        )
    }
}

pub struct ProcessedLine {
    pub rich_text: String,
    pub clean_text: String,
    pub spans: Vec<SpanData>,
    pub header_level: i32,
    pub is_special: bool,
    pub is_comment: bool,
    pub is_table_content: bool,
    pub is_table_start: bool,
    pub is_code_block: bool,
    pub is_code_start: bool,
    pub is_code_content: bool,
    pub is_hr: bool,
    pub table_title: String,
    pub table_rows: Vec<Vec<String>>,
    pub code_content: String,
}

fn convert_pgml_to_rich_text_by_lines(tokens: &[Token]) -> Vec<ProcessedLine> {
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
    let mut table_rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut in_footnote = false;
    let mut footnote_content = String::new();
    let mut footnote_param: Option<String> = None;
    let mut footnote_tag_stack: Vec<(String, String)> = Vec::new();
    let mut footnotes: Vec<(String, Option<String>)> = Vec::new();
    let mut in_code_block = false;
    let mut current_is_code_block = false;
    let mut current_is_hr = false;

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
                    });

                    // Headers and Data rows (is_table_content = true)
                    for row in &table_rows {
                        let orig_row_text = row.join("\t");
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
                    });

                    table_rows.clear();
                    table_name = None;
                    current_is_special = false;
                }
                Token::Text(s) => {
                    let parts: Vec<String> = s.split('\t')
                        .map(|x| x.trim().to_string())
                        .collect();
                    if parts.len() > 1 {
                        current_row.extend(parts);
                    } else {
                        let space_parts: Vec<String> = s.split("    ")
                            .map(|x| x.trim().to_string())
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
                                footnote_content.push_str("*");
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
                                                "적" | "적색" | "빨강" | "빨간색" => "red".to_string(),
                                                "녹" | "녹색" | "초록" | "초록색" => "green".to_string(),
                                                "청" | "청색" | "파랑" | "파란색" => "blue".to_string(),
                                                "흑" | "흑색" | "검정" | "검은색" => "black".to_string(),
                                                "백" | "백색" | "흰색" | "하얀색" => "white".to_string(),
                                                "황" | "황색" | "노랑" | "노란색" => "yellow".to_string(),
                                                "청록" | "청록색" => "cyan".to_string(),
                                                "자홍" | "자홍색" => "magenta".to_string(),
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
                    footnote_content.push_str(" ");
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
            }
            Token::CodeBlockOpen(_) => {
                in_code_block = true;
                current_is_code_block = true;
                last_was_header = false;
                current_is_special = true;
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
                            current_line_html.push_str("*");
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
                                            "적" | "적색" | "빨강" | "빨간색" => "red".to_string(),
                                            "녹" | "녹색" | "초록" | "초록색" => "green".to_string(),
                                            "청" | "청색" | "파랑" | "파란색" => "blue".to_string(),
                                            "흑" | "흑색" | "검정" | "검은색" => "black".to_string(),
                                            "백" | "백색" | "흰색" | "하얀색" => "white".to_string(),
                                            "황" | "황색" | "노랑" | "노란색" => "yellow".to_string(),
                                            "청록" | "청록색" => "cyan".to_string(),
                                            "자홍" | "자홍색" => "magenta".to_string(),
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
                let mut color = slint::Color::from_argb_u8(255, 0, 0, 0);
                for (open, close) in tag_stack.iter().rev() {
                    if close == "</font>" || close == "</u></font>" {
                        if let Some(start) = open.find("color='") {
                            let color_str = &open[start + 7..];
                            if let Some(end) = color_str.find("'") {
                                let c = &color_str[..end];
                                has_color = true;
                                if c.starts_with("rgb(") {
                                    let parts: Vec<&str> = c[4..c.len()-1].split(',').collect();
                                    if parts.len() == 3 {
                                        color = slint::Color::from_argb_u8(255, parts[0].parse().unwrap_or(0), parts[1].parse().unwrap_or(0), parts[2].parse().unwrap_or(0));
                                    }
                                } else if c == "red" { color = slint::Color::from_argb_u8(255, 255, 0, 0); }
                                else if c == "green" { color = slint::Color::from_argb_u8(255, 0, 255, 0); }
                                else if c == "blue" { color = slint::Color::from_argb_u8(255, 0, 0, 255); }
                                else if c == "black" { color = slint::Color::from_argb_u8(255, 0, 0, 0); }
                                else if c == "white" { color = slint::Color::from_argb_u8(255, 255, 255, 255); }
                                else if c == "yellow" { color = slint::Color::from_argb_u8(255, 255, 255, 0); }
                                else if c == "cyan" { color = slint::Color::from_argb_u8(255, 0, 255, 255); }
                                else if c == "magenta" { color = slint::Color::from_argb_u8(255, 255, 0, 255); }
                                else if c.starts_with("#") {
                                    if c.len() == 7 {
                                        if let Ok(r) = u8::from_str_radix(&c[1..3], 16) {
                                            if let Ok(g) = u8::from_str_radix(&c[3..5], 16) {
                                                if let Ok(b) = u8::from_str_radix(&c[5..7], 16) {
                                                    color = slint::Color::from_argb_u8(255, r, g, b);
                                                }
                                            }
                                        }
                                    }
                                }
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
                });
                current_line_html.clear();
                current_line_plain.clear();
                current_spans.clear();
                current_header_level = 0;
                last_was_header = false;
                current_is_comment = false;
                current_is_hr = false;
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
    lines_rich_text.push(ProcessedLine {
        rich_text: String::new(),
        clean_text: "[CD]".to_string(),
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
        } else {
            if let Some(start) = code_start_idx {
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
                    let cells: slint::SharedVector<slint::SharedString> = r.iter().map(|s| s.clone().into()).collect();
                    slint_table_rows.push(TableRow {
                        cells: Rc::new(VecModel::from(cells.to_vec())).into(),
                    });
                }
            }
            let slint_table_rows: ModelRc<TableRow> = Rc::new(VecModel::from(slint_table_rows.to_vec())).into();
            
            let mut slint_spans: slint::SharedVector<SpanData> = Default::default();
            if let Some(r_info) = rich_info {
                for span in &r_info.spans {
                    slint_spans.push(span.clone());
                }
            }
            let slint_spans_model: ModelRc<SpanData> = Rc::new(VecModel::from(slint_spans.to_vec())).into();
            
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
                table_title: table_title.into(),
                table_rows: slint_table_rows,
                code_content: rich_info.map(|x| x.code_content.clone()).unwrap_or_default().into(),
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
                    let cells: Vec<slint::SharedString> = r.iter().map(|s| s.clone().into()).collect();
                    slint_tr_vec.push(TableRow {
                        cells: Rc::new(VecModel::from(cells)).into(),
                    });
                }
                let slint_table_rows: ModelRc<TableRow> = Rc::new(VecModel::from(slint_tr_vec)).into();

                let mut slint_spans: slint::SharedVector<SpanData> = Default::default();
                for span in &rich_info.spans {
                    slint_spans.push(span.clone());
                }
                let slint_spans_model: ModelRc<SpanData> = Rc::new(VecModel::from(slint_spans.to_vec())).into();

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

    ui.on_line_edited(move |idx, new_text| {
        let idx = idx as usize;
        let mut lines = raw_lines_rc_clone.borrow_mut();
        
        let new_lines_part: Vec<String> = new_text.to_string().split('\n').map(|s| s.to_string()).collect();
        let new_lines_part = if new_lines_part.is_empty() { vec![String::new()] } else { new_lines_part };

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
                    
                    if start <= text.len() && end <= text.len() && start <= end
                        && text.is_char_boundary(start) && text.is_char_boundary(end) {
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
        let mut lines = raw_lines_rc_cell.borrow_mut();
        let target_line = line_idx as usize + 1 + row_idx as usize;
        if target_line < lines.len() {
            let row_text = &lines[target_line];
            let mut parts: Vec<String> = if row_text.contains('\t') {
                row_text.split('\t').map(|s| s.to_string()).collect()
            } else if row_text.contains("    ") {
                row_text.split("    ").map(|s| s.to_string()).collect()
            } else {
                vec![row_text.clone()]
            };
            
            let c_idx = col_idx as usize;
            if parts.len() <= c_idx {
                parts.resize(c_idx + 1, String::new());
            }
            parts[c_idx] = new_text.to_string();
            lines[target_line] = parts.join("\t");
            update_all_lines_cell(&lines);
            
            if let Some(ui) = ui_handle_cell.upgrade() {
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
                    "[/TBL]".to_string()
                ];
                
                // 현재 줄이 비어있으면 해당 줄에 덮어쓰고 나머지는 밑으로, 그렇지 않으면 아래에 삽입
                if current_line_idx < lines.len() && lines[current_line_idx].trim().is_empty() {
                    lines.splice(current_line_idx..current_line_idx + 1, table_template);
                } else {
                    let insert_pos = if current_line_idx >= lines.len() { lines.len() } else { current_line_idx + 1 };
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
                        let file_name = path.file_name().and_then(|f| f.to_str()).unwrap_or("Untitled.pgml");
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

    let ui_handle = ui.as_weak();
    let raw_lines_rc_save_as = raw_lines_rc.clone();
    ui.on_save_as_requested(move || {
        if let Some(ui) = ui_handle.upgrade() {
            if let Some(path) = rfd::FileDialog::new().set_file_name(&ui.get_file_name().to_string()).save_file() {
                let content = raw_lines_rc_save_as.borrow().join("\n");
                match std::fs::write(&path, content) {
                    Ok(_) => {
                        let file_name = path.file_name().and_then(|f| f.to_str()).unwrap_or("Untitled.pgml");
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
            if let Some(path) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("output.pdf").save_file() {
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

// ── printpdf 기반 PDF 생성 유틸리티 ───────────────────────────────────────────────
fn export_to_pdf(lines: &[String], target_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    use printpdf::*;

    // 1. 문서 생성 (v0.10.0에서는 제목만 필요하며 페이지/레이어는 나중에 with_pages로 조립)
    let mut doc = PdfDocument::new("PGML Exported Document");

    // 2. 한국 시스템에 존재하는 한글 폰트 자동 검색 및 로드
    let font_paths = [
        "/usr/share/fonts/truetype/nanum/NanumGothic.ttf",
        "/usr/share/fonts/truetype/nanum/NanumBarunGothic.ttf",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ];

    let mut font_handle = None;
    for path in &font_paths {
        if std::path::Path::new(path).exists() {
            if let Ok(bytes) = std::fs::read(path) {
                if let Some(parsed_font) = ParsedFont::from_bytes(&bytes, 0, &mut Vec::new()) {
                    let font_id = doc.add_font(&parsed_font);
                    font_handle = Some(ops::PdfFontHandle::External(font_id));
                    break;
                }
            }
        }
    }

    // 폴백 빌트인 헬베티카
    let font_handle = font_handle.unwrap_or(ops::PdfFontHandle::Builtin(BuiltinFont::Helvetica));

    // 3. 페이지 레이아웃 처리 및 Op 생성
    let margin_left = Mm(20.0);
    let mut current_y = Mm(270.0);
    let line_height = Mm(6.0);
    let page_bottom_limit = Mm(25.0);

    let mut pages = Vec::new();
    let mut current_ops = Vec::new();

    current_ops.push(Op::StartTextSection);
    current_ops.push(Op::SetFont {
        font: font_handle.clone(),
        size: Pt(11.0),
    });

    for line in lines {
        if current_y < page_bottom_limit {
            // 현재 페이지 마감
            current_ops.push(Op::EndTextSection);
            pages.push(PdfPage::new(Mm(210.0), Mm(297.0), current_ops));

            // 새 페이지 생성
            current_ops = Vec::new();
            current_ops.push(Op::StartTextSection);
            current_ops.push(Op::SetFont {
                font: font_handle.clone(),
                size: Pt(11.0),
            });
            current_y = Mm(270.0);
        }

        if !line.is_empty() {
            // 텍스트 위치 잡고 출력
            current_ops.push(Op::SetTextCursor {
                pos: Point::new(margin_left, current_y),
            });
            current_ops.push(Op::ShowText {
                items: vec![TextItem::Text(line.clone())],
            });
        }
        current_y -= line_height;
    }

    // 마지막 남은 페이지 마감 및 주입
    current_ops.push(Op::EndTextSection);
    pages.push(PdfPage::new(Mm(210.0), Mm(297.0), current_ops));

    doc.with_pages(pages);

    // 4. PDF 문서 저장
    let bytes = doc.save(&PdfSaveOptions::default(), &mut Vec::new());
    std::fs::write(target_path, bytes)?;

    Ok(())
}

