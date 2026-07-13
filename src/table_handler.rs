pub fn handle_cell_edited(
    raw_lines: &mut Vec<String>,
    line_idx: usize,
    row_idx: usize,
    col_idx: usize,
    new_text: &str,
) {
    let target_line = line_idx + 1 + row_idx;
    if target_line < raw_lines.len() {
        let row_text = &raw_lines[target_line];
        let mut parts: Vec<String> = if row_text.contains('\t') {
            row_text.split('\t').map(|s| s.to_string()).collect()
        } else if row_text.contains("    ") {
            row_text.split("    ").map(|s| s.to_string()).collect()
        } else {
            vec![row_text.clone()]
        };

        if parts.len() <= col_idx {
            parts.resize(col_idx + 1, String::new());
        }
        parts[col_idx] = new_text.to_string();
        raw_lines[target_line] = parts.join("\t");
    }
}

pub fn handle_title_edited(
    raw_lines: &mut Vec<String>,
    line_idx: usize,
    new_title: &str,
) {
    if line_idx < raw_lines.len() {
        let current_line = &raw_lines[line_idx];
        let upper = current_line.to_uppercase();
        if upper.starts_with("[TL") || upper.starts_with("[TB") {
            if new_title.trim().is_empty() {
                raw_lines[line_idx] = "[TL]".to_string();
            } else {
                raw_lines[line_idx] = format!("[TL {}]", new_title);
            }
        }
    }
}

pub fn delete_table(raw_lines: &mut Vec<String>, start_idx: usize) {
    if start_idx >= raw_lines.len() {
        return;
    }
    let mut end_idx = start_idx;
    for i in start_idx..raw_lines.len() {
        let upper = raw_lines[i].trim().to_uppercase();
        if upper.starts_with("[/TBL]") || upper.starts_with("[/TL]") || upper.starts_with("[/TB]") {
            end_idx = i;
            break;
        }
    }
    raw_lines.drain(start_idx..=end_idx);
}

pub fn add_row(raw_lines: &mut Vec<String>, line_idx: usize, row_idx: usize, num_cols: usize) {
    let target_line = line_idx + 1 + row_idx;
    if target_line <= raw_lines.len() {
        let new_row = vec![""; std::cmp::max(1, num_cols)].join("\t");
        raw_lines.insert(target_line, new_row);
    }
}

pub fn add_col(raw_lines: &mut Vec<String>, line_idx: usize, col_idx: usize) {
    if line_idx >= raw_lines.len() { return; }
    
    let mut end_idx = line_idx;
    for i in line_idx..raw_lines.len() {
        let upper = raw_lines[i].trim().to_uppercase();
        if upper.starts_with("[/TBL]") || upper.starts_with("[/TL]") || upper.starts_with("[/TB]") {
            end_idx = i;
            break;
        }
    }
    
    for i in (line_idx + 1)..end_idx {
        let row_text = &raw_lines[i];
        let mut parts: Vec<String> = if row_text.contains('\t') {
            row_text.split('\t').map(|s| s.to_string()).collect()
        } else if row_text.contains("    ") {
            row_text.split("    ").map(|s| s.to_string()).collect()
        } else {
            vec![row_text.clone()]
        };
        
        if parts.len() < col_idx {
            parts.resize(col_idx, String::new());
        }
        parts.insert(col_idx, String::new());
        raw_lines[i] = parts.join("\t");
    }
}
