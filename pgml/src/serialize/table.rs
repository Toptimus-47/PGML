//! 표 직렬화 규칙 — Sprint 7 `S7-2a` (ADR-S7 §2.2, 명세 §1.6).
//!
//! Why: 여는 태그 별칭·제목 구분자·셀 이스케이프·구분자 오류·탭 조인 규칙이 에디터에만 있으면
//! 직렬화 규칙이 이원화된다. 코어 단일 구현으로 승격하고 에디터는 위임만 남긴다(ADR-S7 `R5`).
//!
//! 정본 규칙: 셀 구분자 = 탭(`G2`), 셀 개수 = 구분자 개수(`G3`), 여는 태그 별칭 보존(`G4`),
//! 셀 내 `[` 는 백틱 이스케이프(`G11`), 백틱 자체는 이중 백틱(`G10`).

use super::SerializeError;

/// 표 여는 태그 별칭 — 세 별칭은 **동등**하다(명세 §1.6.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TableTag {
    #[default]
    Tbl,
    Tl,
    Tb,
}

impl TableTag {
    /// 정본 표기 문자열.
    pub fn as_str(self) -> &'static str {
        match self {
            TableTag::Tbl => "TBL",
            TableTag::Tl => "TL",
            TableTag::Tb => "TB",
        }
    }

    /// 라인 선두의 표 여는 태그 별칭을 판정한다.
    /// Why: `[TBL` 접두 판정 순서가 `[TL`/`[TB` 보다 먼저여야 `TBL` 이 `TB` 로 오판되지 않는다.
    pub fn from_open_tag(line: &str) -> Option<Self> {
        let upper = line.trim().to_uppercase();
        if upper.starts_with("[TBL") {
            Some(TableTag::Tbl)
        } else if upper.starts_with("[TL") {
            Some(TableTag::Tl)
        } else if upper.starts_with("[TB") {
            Some(TableTag::Tb)
        } else {
            None
        }
    }
}

/// 표기 보존 정보 — 여는 태그 별칭과 제목 구분자 원표기.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableNotation {
    pub tag: TableTag,
    pub title_delim: Option<char>,
}

impl Default for TableNotation {
    fn default() -> Self {
        Self {
            tag: TableTag::Tbl,
            title_delim: None,
        }
    }
}

impl TableNotation {
    pub fn new(tag: TableTag, title_delim: Option<char>) -> Self {
        Self { tag, title_delim }
    }

    /// 원본 별칭·구분자를 보존한 여는 태그를 만든다 (ADR-004 `G4`).
    pub fn open_tag(&self, title: &str) -> String {
        if title.trim().is_empty() {
            return format!("[{}]", self.tag.as_str());
        }
        match self.title_delim {
            Some(':') => format!("[{}:{}]", self.tag.as_str(), title),
            Some(';') => format!("[{};{}]", self.tag.as_str(), title),
            // Why: 구분자 미상(사용자가 제목을 새로 입력) → 괄호 형식(비정본이지만 유효)으로 폴백 (`G5`).
            _ => format!("[{}({})]", self.tag.as_str(), title),
        }
    }

    /// 닫는 태그 — 여는 태그와 같은 별칭을 쓴다.
    pub fn close_tag(&self) -> String {
        format!("[/{}]", self.tag.as_str())
    }
}

/// 셀에 포함된 열 구분자 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelimiterKind {
    /// 정본 구분자.
    Tab,
    /// 읽기 관용 구분자(공백 4개 연속).
    FourSpaces,
}

/// 셀 내용을 PGML 안전 문자열로 이스케이프한다 (`G10`, `G11`, 명세 §2.8).
pub fn escape_cell(cell: &str) -> String {
    let mut out = String::with_capacity(cell.len());
    for ch in cell.chars() {
        match ch {
            '`' => out.push_str("``"),
            '[' => out.push_str("`["),
            _ => out.push(ch),
        }
    }
    out
}

/// 표를 PGML 마크업 줄 목록으로 직렬화한다.
///
/// # Errors
///
/// 셀에 열 구분자(탭/연속 공백 4개)가 포함되면 [`SerializeError::CellContainsDelimiter`] 를 반환한다.
/// 무음 변형 대신 오류로 표면화하는 것이 계약이다(ADR-S7 §2.1 오류 계약).
pub fn serialize_table(
    notation: &TableNotation,
    title: &str,
    rows: &[Vec<String>],
) -> Result<Vec<String>, SerializeError> {
    let rendered: Vec<Vec<String>> = rows
        .iter()
        .map(|row| row.iter().map(|cell| escape_cell(cell)).collect())
        .collect();
    serialize_table_from_rendered(notation, title, &rendered)
}

/// **이미 PGML 안전 문자열로 렌더링된** 셀을 표 마크업으로 조립한다.
///
/// Why: 문서 단위 직렬화는 셀 인라인 서식(`[B]…[/TC]`)을 살려야 하므로 이스케이프를 호출자가
///      이미 마친 상태로 넘긴다. 조립·검증 로직은 [`serialize_table`] 과 **동일 구현**을 공유한다
///      (ADR-S7 §2.2 — 규칙 이원화 금지).
pub fn serialize_table_from_rendered(
    notation: &TableNotation,
    title: &str,
    rendered_rows: &[Vec<String>],
) -> Result<Vec<String>, SerializeError> {
    validate_cells(rendered_rows)?;

    let mut markup = Vec::with_capacity(rendered_rows.len() + 2);
    markup.push(notation.open_tag(title));
    for row in rendered_rows {
        let joined = row.join("\t");
        if joined.is_empty() {
            // Why: 빈 행을 빈 문자열로 두면 파일 재파싱 시 행이 유실된다 — 공백 1칸으로 보존한다.
            markup.push(" ".to_string());
        } else {
            markup.push(joined);
        }
    }
    markup.push(notation.close_tag());
    Ok(markup)
}

/// 셀에 열 구분자가 섞였는지 검사한다 — 섞이면 저장 자체를 거부한다 (`D5`).
fn validate_cells(rows: &[Vec<String>]) -> Result<(), SerializeError> {
    for (row_idx, row) in rows.iter().enumerate() {
        for (col_idx, cell) in row.iter().enumerate() {
            if cell.contains('\t') {
                return Err(SerializeError::CellContainsDelimiter {
                    row: row_idx,
                    col: col_idx,
                    kind: DelimiterKind::Tab,
                });
            }
            if cell.contains("    ") {
                return Err(SerializeError::CellContainsDelimiter {
                    row: row_idx,
                    col: col_idx,
                    kind: DelimiterKind::FourSpaces,
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(rows: &[&[&str]]) -> Vec<Vec<String>> {
        rows.iter()
            .map(|r| r.iter().map(|c| c.to_string()).collect())
            .collect()
    }

    #[test]
    fn escape_cell_handles_backtick_and_bracket() {
        assert_eq!(escape_cell("plain"), "plain");
        assert_eq!(escape_cell("a`b"), "a``b");
        assert_eq!(escape_cell("[B]"), "`[B]");
    }

    #[test]
    fn open_tag_preserves_alias_and_delimiter() {
        assert_eq!(TableNotation::new(TableTag::Tl, None).open_tag(""), "[TL]");
        assert_eq!(
            TableNotation::new(TableTag::Tb, Some('(')).open_tag("제목"),
            "[TB(제목)]"
        );
        assert_eq!(
            TableNotation::new(TableTag::Tbl, Some(':')).open_tag("제목"),
            "[TBL:제목]"
        );
        assert_eq!(
            TableNotation::new(TableTag::Tl, Some(';')).open_tag("제목"),
            "[TL;제목]"
        );
        // 구분자 미상 + 제목 존재 → 괄호 폴백 (G5)
        assert_eq!(
            TableNotation::new(TableTag::Tl, None).open_tag("제목"),
            "[TL(제목)]"
        );
    }

    #[test]
    fn close_tag_matches_open_alias() {
        assert_eq!(TableNotation::new(TableTag::Tb, None).close_tag(), "[/TB]");
        assert_eq!(TableNotation::new(TableTag::Tl, None).close_tag(), "[/TL]");
    }

    #[test]
    fn from_open_tag_distinguishes_aliases() {
        assert_eq!(TableTag::from_open_tag("[TBL(x)]"), Some(TableTag::Tbl));
        assert_eq!(TableTag::from_open_tag("  [TL:y]"), Some(TableTag::Tl));
        assert_eq!(TableTag::from_open_tag("[TB]"), Some(TableTag::Tb));
        assert_eq!(TableTag::from_open_tag("본문 [TL]"), None);
    }

    #[test]
    fn serialize_table_joins_cells_with_tab() {
        let rows = cells(&[&["셀1", "셀2"], &["a", "b"]]);
        let out = serialize_table(&TableNotation::new(TableTag::Tl, Some('(')), "제목", &rows)
            .expect("serialize");
        assert_eq!(out, vec!["[TL(제목)]", "셀1\t셀2", "a\tb", "[/TL]"]);
    }

    #[test]
    fn serialize_table_preserves_empty_cells() {
        // G3: 셀 개수는 구분자 개수로 결정된다 — 가운데 빈 셀이 사라지면 안 된다.
        let rows = cells(&[&["A", "", "C"]]);
        let out = serialize_table(&TableNotation::default(), "", &rows).expect("serialize");
        assert_eq!(out[1], "A\t\tC");
    }

    #[test]
    fn serialize_table_keeps_empty_row_as_space() {
        let rows: Vec<Vec<String>> = vec![vec![]];
        let out = serialize_table(&TableNotation::default(), "", &rows).expect("serialize");
        assert_eq!(out, vec!["[TBL]", " ", "[/TBL]"]);
    }

    #[test]
    fn serialize_table_rejects_tab_in_cell() {
        let rows = cells(&[&["ok", "bad\tcell"]]);
        let err = serialize_table(&TableNotation::default(), "", &rows).expect_err("tab must fail");
        assert_eq!(
            err,
            SerializeError::CellContainsDelimiter {
                row: 0,
                col: 1,
                kind: DelimiterKind::Tab
            }
        );
    }

    #[test]
    fn serialize_table_rejects_four_spaces_in_cell() {
        let rows = cells(&[&["ok"], &["a    b"]]);
        let err =
            serialize_table(&TableNotation::default(), "", &rows).expect_err("spaces must fail");
        assert_eq!(
            err,
            SerializeError::CellContainsDelimiter {
                row: 1,
                col: 0,
                kind: DelimiterKind::FourSpaces
            }
        );
    }

    #[test]
    fn serialize_table_escapes_cell_brackets() {
        let rows = cells(&[&["[B]굵게"]]);
        let out = serialize_table(&TableNotation::default(), "", &rows).expect("serialize");
        assert_eq!(out[1], "`[B]굵게");
    }
}
