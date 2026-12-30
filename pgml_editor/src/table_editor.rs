use pgml::serialize::{DelimiterKind, SerializeError, TableNotation, TableTag, serialize_table};

/// 코어 직렬화 오류 → 사용자향 한국어 문구.
/// Why: 오류 타입은 코어가, 표시 문구는 표면이 책임진다 (ADR-S7 §2.1 오류 계약).
fn serialize_error_message(err: SerializeError) -> String {
    match err {
        SerializeError::CellContainsDelimiter { row, col, kind } => match kind {
            DelimiterKind::Tab => format!(
                "표 {}행 {}열 셀에 탭(열 구분자)이 포함되어 저장할 수 없습니다.",
                row + 1,
                col + 1
            ),
            DelimiterKind::FourSpaces => format!(
                "표 {}행 {}열 셀에 연속 공백 4개(열 구분자)가 포함되어 저장할 수 없습니다.",
                row + 1,
                col + 1
            ),
        },
    }
}

/// 표 종료 태그 별칭(`[/TBL]`, `[/TL]`, `[/TB]`)을 인식한다.
/// Why: 별칭 판정이 multiple 위치에 중복되면 규칙이 어긋난다 → 단일 술어로 통일 (WS2-a, ADR-004 G4).
pub fn is_table_close_tag(line: &str) -> bool {
    let t = line.trim().to_uppercase();
    t.starts_with("[/TBL]") || t.starts_with("[/TL]") || t.starts_with("[/TB]")
}

/// `start`부터 스캔해 표 종료 태그 라인의 인덱스를 반환한다. 못 찾으면 `None`.
/// Why: 삭제/직렬화가 동일한 경계 판정을 공유하도록 단일 함수로 추출 (WS2-a).
pub fn find_table_end(raw_lines: &[String], start: usize) -> Option<usize> {
    if start >= raw_lines.len() {
        return None;
    }
    raw_lines
        .iter()
        .enumerate()
        .skip(start)
        .find(|(_, line)| is_table_close_tag(line))
        .map(|(i, _)| i)
}

#[derive(Debug, Clone)]
pub struct TableEditViewModel {
    pub line_idx: usize,
    pub title: String,
    pub rows: Vec<Vec<String>>,
    /// 원본 여는 태그 별칭(`TBL`/`TL`/`TB`). 직렬화 시 사용자 표기를 보존한다 (D1, ADR-004 G4).
    pub tag: String,
    /// 제목 구분자(`(` / `:` / `;`). 제목이 없으면 `None`.
    pub title_delim: Option<char>,
}

impl Default for TableEditViewModel {
    fn default() -> Self {
        Self {
            line_idx: 0,
            title: String::new(),
            rows: Vec::new(),
            tag: "TBL".to_string(),
            title_delim: None,
        }
    }
}

impl TableEditViewModel {
    /// raw_lines에서 line_idx 위치의 표를 파싱하여 TableEditViewModel을 생성합니다.
    pub fn from_raw_lines(raw_lines: &[String], line_idx: usize) -> Option<Self> {
        if line_idx >= raw_lines.len() {
            return None;
        }

        let start_line = &raw_lines[line_idx];
        let upper_start = start_line.trim().to_uppercase();
        // Why: 별칭 판정 규칙은 코어와 단일 구현을 공유한다 (ADR-S7 §2.2 — 규칙 이원화 금지).
        let tag = TableTag::from_open_tag(start_line)?.as_str().to_string();

        // 타이틀 추출: [TBL(Title)], [TL(Title)], [TB(Title)] 등
        // 또는 [TBL:Title], [TBL;Title] 형식
        let mut title = String::new();
        let mut title_delim: Option<char> = None;
        // 1) () 괄호 형식 (최우선)
        if upper_start.contains('(')
            && upper_start.contains(')')
            && let Some(start_pos) = start_line.find('(')
            && let Some(end_pos) = start_line.find(')')
            && start_pos < end_pos
        {
            title = start_line[start_pos + 1..end_pos].to_string();
            title_delim = Some('(');
        }
        // 2) : 콜론 형식
        else if let Some(col_idx) = start_line.find(':') {
            title = start_line[col_idx + 1..]
                .trim_end_matches(']')
                .trim()
                .to_string();
            title_delim = Some(':');
        }
        // 3) ; 세미콜론 형식
        else if let Some(semi_idx) = start_line.find(';') {
            title = start_line[semi_idx + 1..]
                .trim_end_matches(']')
                .trim()
                .to_string();
            title_delim = Some(';');
        }

        let mut rows = Vec::new();
        let mut current_idx = line_idx + 1;

        while current_idx < raw_lines.len() {
            let line = &raw_lines[current_idx];
            if is_table_close_tag(line) {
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
            tag,
            title_delim,
        })
    }

    /// 표기 보존 정보를 코어 타입으로 변환한다.
    /// Why: 뷰모델의 `tag` 는 화면·테스트 편의를 위한 문자열이며, 직렬화 계약은 코어 타입이 정본이다.
    fn notation(&self) -> TableNotation {
        let tag = match self.tag.trim().to_uppercase().as_str() {
            "TL" => TableTag::Tl,
            "TB" => TableTag::Tb,
            _ => TableTag::Tbl,
        };
        TableNotation::new(tag, self.title_delim)
    }

    /// 뷰모델을 PGML 마크업 줄 목록으로 직렬화한다.
    ///
    /// 규칙 본체(별칭·구분자·이스케이프·탭 조인·구분자 오류)는 코어
    /// [`pgml::serialize::table::serialize_table`] 이 정본이며, 여기서는 **문구 변환만** 한다
    /// (ADR-S7 §2.2-2 — 규칙 중복 구현 금지).
    pub fn try_to_pgml_markup(&self) -> Result<Vec<String>, String> {
        serialize_table(&self.notation(), &self.title, &self.rows).map_err(serialize_error_message)
    }

    /// raw_lines 원본 텍스트에 현재 뷰모델의 수정 내역을 적용합니다.
    /// 직렬화가 실패하면 raw_lines를 변경하지 않고 오류를 반환한다(원본 보존).
    pub fn apply_to_raw_lines(&self, raw_lines: &mut Vec<String>) -> Result<usize, String> {
        if self.line_idx >= raw_lines.len() {
            return Ok(0);
        }

        // 기존 표의 끝 위치를 공용 판정 함수로 찾는다 ([/TBL]/[/TL]/[/TB]).
        let end_idx = find_table_end(raw_lines, self.line_idx).unwrap_or(self.line_idx);

        // Why: 검증 실패 시 splice 이전에 반환 → 원본 표를 손상시키지 않는다 (D5).
        let new_markup = self.try_to_pgml_markup()?;
        let new_len = new_markup.len();

        // 기존 표 라인 범위를 새 마크업으로 교체
        raw_lines.splice(self.line_idx..=end_idx, new_markup);

        Ok(new_len)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_table_close_tag_aliases() {
        // 세 별칭 모두 인식 (ADR-004 G4).
        assert!(is_table_close_tag("[/TBL]"));
        assert!(is_table_close_tag("[/TL]"));
        assert!(is_table_close_tag("[/TB]"));
        assert!(is_table_close_tag("  [/tl]  "));
        // 일반 텍스트/여는 태그는 아님.
        assert!(!is_table_close_tag("[TBL]"));
        assert!(!is_table_close_tag("[/TC]"));
        assert!(!is_table_close_tag("plain"));
    }

    #[test]
    fn test_find_table_end_three_aliases() {
        // Why: 별칭 표를 삭제할 때 올바른 종료 라인을 찾아야 1줄만 지우는 버그가 사라진다 (WS2-a).
        for close in ["[/TBL]", "[/TL]", "[/TB]"] {
            let lines = vec![
                "before".to_string(),
                "[TL(T)]".to_string(),
                "A\tB".to_string(),
                close.to_string(),
                "after".to_string(),
            ];
            assert_eq!(find_table_end(&lines, 1), Some(3), "close={}", close);
        }
    }

    #[test]
    fn test_find_table_end_not_found_returns_none() {
        // 닫는 태그가 없으면 None → 호출부가 삭제를 중단한다.
        let lines = vec!["[TBL]".to_string(), "A\tB".to_string()];
        assert_eq!(find_table_end(&lines, 0), None);
    }

    #[test]
    fn test_from_raw_lines_colon_semicolon() {
        // ':' 구분자 형식
        let colon = vec![
            "[TL:표제목]".to_string(),
            "A\tB".to_string(),
            "[/TL]".to_string(),
        ];
        let model = TableEditViewModel::from_raw_lines(&colon, 0).expect("colon form should parse");
        assert_eq!(model.title, "표제목");
        assert_eq!(model.rows.len(), 1);

        // ';' 구분자 형식
        let semicolon = vec![
            "[TBL;세미제목]".to_string(),
            "X\tY".to_string(),
            "[/TBL]".to_string(),
        ];
        let model2 =
            TableEditViewModel::from_raw_lines(&semicolon, 0).expect("semicolon form should parse");
        assert_eq!(model2.title, "세미제목");
        assert_eq!(model2.rows.len(), 1);
    }

    #[test]
    fn test_serialize_preserves_alias_and_delimiter() {
        // Why: 표를 편집만 해도 [TL]이 [TBL]로 재작성되면 사용자 자산이 무단 변형된다 (D1).
        let lines = vec![
            "[TL(표 제목)]".to_string(),
            "A\tB".to_string(),
            "[/TL]".to_string(),
        ];
        let model = TableEditViewModel::from_raw_lines(&lines, 0).unwrap();
        assert_eq!(model.tag, "TL");
        let out = model.try_to_pgml_markup().unwrap();
        assert_eq!(out[0], "[TL(표 제목)]");
        assert_eq!(out[1], "A\tB");
        assert_eq!(out[2], "[/TL]");

        // ':' 구분자도 보존
        let colon = vec![
            "[TB:제목]".to_string(),
            "X\tY".to_string(),
            "[/TB]".to_string(),
        ];
        let m2 = TableEditViewModel::from_raw_lines(&colon, 0).unwrap();
        let out2 = m2.try_to_pgml_markup().unwrap();
        assert_eq!(out2[0], "[TB:제목]");
        assert_eq!(out2[2], "[/TB]");
    }

    #[test]
    fn test_serialize_escapes_bracket_and_backtick() {
        // 대괄호는 백틱 이스케이프로 보호, 백틱은 이중 백틱 (G10).
        let model = TableEditViewModel {
            line_idx: 0,
            title: String::new(),
            rows: vec![vec!["a[b".to_string(), "c`d".to_string()]],
            tag: "TBL".to_string(),
            title_delim: None,
        };
        let out = model.try_to_pgml_markup().unwrap();
        assert_eq!(out[1], "a`[b\tc``d");
    }

    #[test]
    fn test_serialize_rejects_separator_in_cell() {
        // Why: 셀 안의 탭은 열 구분자와 충돌 → 무음 변형 대신 오류로 표면화 (D5).
        let tab_model = TableEditViewModel {
            rows: vec![vec!["a\tb".to_string()]],
            tag: "TBL".to_string(),
            ..Default::default()
        };
        assert!(tab_model.try_to_pgml_markup().is_err());

        let space_model = TableEditViewModel {
            rows: vec![vec!["a    b".to_string()]],
            tag: "TBL".to_string(),
            ..Default::default()
        };
        assert!(space_model.try_to_pgml_markup().is_err());
    }

    // ── ADR-004 F-7 — 빈 표(행 0개) 진입 계약 ────────────────────

    #[test]
    fn empty_table_parses_to_zero_rows() {
        let lines = vec!["[TL]".to_string(), "[/TL]".to_string()];
        let model = TableEditViewModel::from_raw_lines(&lines, 0).expect("빈 표도 파싱돼야 한다");
        assert!(model.rows.is_empty(), "빈 표는 rows 0 이어야 한다");
    }

    #[test]
    fn first_row_added_to_empty_table() {
        let lines = vec!["[TL]".to_string(), "[/TL]".to_string()];
        let mut model = TableEditViewModel::from_raw_lines(&lines, 0).unwrap();
        // 핸들러가 after_row = rows.len() 으로 호출하는 경로 (ADR-004 §17.4)
        model.add_row(model.rows.len(), 2);
        assert_eq!(model.rows.len(), 1);
        assert_eq!(model.rows[0].len(), 2, "2열 첫 행");

        let markup = model.try_to_pgml_markup().expect("직렬화 성공");
        assert_eq!(markup.len(), 3, "여는 줄 + 행 1 + 닫는 줄");
        assert_eq!(markup[1].split('\t').count(), 2, "탭 조인 2열");
    }

    #[test]
    fn first_row_round_trips() {
        let lines = vec!["[TL]".to_string(), "[/TL]".to_string()];
        let mut model = TableEditViewModel::from_raw_lines(&lines, 0).unwrap();
        model.add_row(model.rows.len(), 2);
        let markup = model.try_to_pgml_markup().unwrap();

        let reparsed = TableEditViewModel::from_raw_lines(&markup, 0).expect("왕복 파싱");
        assert_eq!(reparsed.rows.len(), 1);
        assert_eq!(reparsed.rows[0].len(), 2);
    }

    #[test]
    fn applying_first_row_grows_raw_lines_by_one() {
        let mut lines = vec!["[TL]".to_string(), "[/TL]".to_string()];
        let mut model = TableEditViewModel::from_raw_lines(&lines, 0).unwrap();
        model.add_row(model.rows.len(), 2);
        let new_len = model.apply_to_raw_lines(&mut lines).expect("적용 성공");
        assert_eq!(new_len, 3);
        assert_eq!(lines.len(), 3, "raw_lines 가 2줄 → 3줄");
    }

    #[test]
    fn test_apply_to_raw_lines_preserves_original_on_error() {
        // 직렬화 실패 시 raw_lines는 그대로여야 한다(원본 보존).
        let mut lines = vec![
            "[TBL]".to_string(),
            "A\tB".to_string(),
            "[/TBL]".to_string(),
        ];
        let before = lines.clone();
        let model = TableEditViewModel {
            line_idx: 0,
            rows: vec![vec!["x\ty".to_string()]],
            tag: "TBL".to_string(),
            ..Default::default()
        };
        assert!(model.apply_to_raw_lines(&mut lines).is_err());
        assert_eq!(lines, before);
    }
}
