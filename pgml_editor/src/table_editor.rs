#[derive(Debug, Clone, Default)]
pub struct TableEditViewModel {
    pub line_idx: usize,
    pub title: String,
    pub rows: Vec<Vec<String>>,
}

impl TableEditViewModel {
    /// raw_lines에서 line_idx 위치의 표를 파싱하여 TableEditViewModel을 생성합니다.
    pub fn from_raw_lines(raw_lines: &[String], line_idx: usize) -> Option<Self> {
        if line_idx >= raw_lines.len() {
            return None;
        }

        let start_line = &raw_lines[line_idx];
        let upper_start = start_line.trim().to_uppercase();
        if !upper_start.starts_with("[TBL") && !upper_start.starts_with("[TL") && !upper_start.starts_with("[TB") {
            return None;
        }

        // 타이틀 추출: [TBL(Title)], [TL(Title)], [TB(Title)] 등
        // 또는 [TBL:Title], [TBL;Title] 형식
        let mut title = String::new();
        // 1) () 괄호 형식 (최우선)
        if upper_start.contains('(') && upper_start.contains(')')
            && let Some(start_pos) = start_line.find('(')
                && let Some(end_pos) = start_line.find(')')
                    && start_pos < end_pos {
                        title = start_line[start_pos + 1..end_pos].to_string();
                    }
        // 2) : 콜론 형식
        else if let Some(col_idx) = start_line.find(':') {
            title = start_line[col_idx + 1..].trim_end_matches(']').trim().to_string();
        }
        // 3) ; 세미콜론 형식
        else if let Some(semi_idx) = start_line.find(';') {
            title = start_line[semi_idx + 1..].trim_end_matches(']').trim().to_string();
        }

        let mut rows = Vec::new();
        let mut current_idx = line_idx + 1;

        while current_idx < raw_lines.len() {
            let line = &raw_lines[current_idx];
            let trimmed_upper = line.trim().to_uppercase();
            if trimmed_upper.starts_with("[/TBL]") || trimmed_upper.starts_with("[/TL]") || trimmed_upper.starts_with("[/TB]") {
                break;
            }

            // 각 셀 분리: 탭(\t) 혹은 4칸 공백 기준
            let row_cells: Vec<String> = if line.contains('\t') {
                line.split('\t').map(|s| s.to_string()).collect()
            } else if line.contains("    ") {
                line.split("    ").map(|s| s.to_string()).collect()
            } else {
                vec![line.clone()]
            };

            rows.push(row_cells);
            current_idx += 1;
        }

        // Normalize: pad all rows to the max cell count across the table
        let max_cells = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        for row in rows.iter_mut() {
            while row.len() < max_cells {
                row.push(String::new());
            }
        }

        Some(TableEditViewModel {
            line_idx,
            title,
            rows,
        })
    }

    /// 현재 뷰모델의 상태를 PGML 마크업 줄 목록으로 직렬화합니다.
    pub fn to_pgml_markup(&self) -> Vec<String> {
        let mut markup = Vec::new();
        if self.title.trim().is_empty() {
            markup.push("[TBL]".to_string());
        } else {
            markup.push(format!("[TBL({})]", self.title));
        }

        for row in &self.rows {
            // Escape tab characters inside cell content to prevent PGML structure corruption.
            // Each cell's internal \t is replaced with 4 spaces before joining with \t separators.
            let escaped: Vec<String> = row.iter().map(|c| c.replace('\t', "    ")).collect();
            let joined = escaped.join("\t");
            if joined.is_empty() {
                // 빈 문자열이면 행이 유실됨. 공백으로 대체하여 유지
                markup.push(" ".to_string());
            } else {
                markup.push(joined);
            }
        }

        markup.push("[/TBL]".to_string());
        markup
    }

    /// raw_lines 원본 텍스트에 현재 뷰모델의 수정 내역을 적용합니다.
    pub fn apply_to_raw_lines(&self, raw_lines: &mut Vec<String>) -> usize {
        if self.line_idx >= raw_lines.len() {
            return 0;
        }

        // 기존 표의 끝 위치 [/TBL], [/TL], [/TB] 찾기
        let mut end_idx = self.line_idx;
        for i in self.line_idx..raw_lines.len() {
            let trimmed_upper = raw_lines[i].trim().to_uppercase();
            if trimmed_upper.starts_with("[/TBL]") || trimmed_upper.starts_with("[/TL]") || trimmed_upper.starts_with("[/TB]") {
                end_idx = i;
                break;
            }
        }

        let new_markup = self.to_pgml_markup();
        let new_len = new_markup.len();
        
        // 기존 표 라인 범위를 새 마크업으로 교체
        raw_lines.splice(self.line_idx..=end_idx, new_markup);
        
        new_len
    }

    /// 셀을 편집합니다.
    pub fn edit_cell(&mut self, row: usize, col: usize, text: String) {
        if row >= self.rows.len() {
            return;
        }
        let cells = &mut self.rows[row];
        if col >= cells.len() {
            cells.resize(col + 1, String::new());
        }
        cells[col] = text;
    }

    /// 제목을 편집합니다.
    pub fn edit_title(&mut self, title: String) {
        self.title = title;
    }

    /// 행을 추가합니다.
    pub fn add_row(&mut self, after_row: usize, num_cols: usize) {
        let new_row = vec![String::new(); num_cols];
        if after_row >= self.rows.len() {
            self.rows.push(new_row);
        } else {
            self.rows.insert(after_row + 1, new_row);
        }
    }

    /// 열을 추가합니다.
    pub fn add_col(&mut self, after_col: usize) {
        for row in &mut self.rows {
            if after_col >= row.len() {
                row.push(String::new());
            } else {
                row.insert(after_col + 1, String::new());
            }
        }
    }

    /// 행을 삭제합니다.
    pub fn delete_row(&mut self, row_idx: usize) {
        if row_idx < self.rows.len() {
            self.rows.remove(row_idx);
        }
    }

    /// 열을 삭제합니다.
    pub fn delete_col(&mut self, col_idx: usize) {
        for row in &mut self.rows {
            if col_idx < row.len() {
                row.remove(col_idx);
            }
        }
    }
}
