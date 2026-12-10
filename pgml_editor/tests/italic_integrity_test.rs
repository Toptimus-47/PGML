//! S4-2 회귀 테스트 — 이탤릭 표시가 원문을 변형하지 않아야 한다.
//!
//! 계약 출처: `Documents/SDD_Sprint4_Editing_Experience.md` §2.4, `plans/sprint4_decision_record.md` D10=A,
//! `plans/grammar_canon_adr.md` ADR-004 G7.
//!
//! 과거 구현은 라틴 문자를 수학 이탤릭(U+1D434~)으로 치환해
//! 화면에는 이탤릭처럼 보였지만 복사·검색 텍스트가 원문과 달라졌다(S4-2에서 제거).
//! 이 테스트는 어댑터 출력 `SpanData.text` 가 원문과 바이트 단위로 일치함을 고정한다.

use pgml::span::{CellData, SpanData as PgmlSpan};
use pgml_editor::editor_adapter::document_to_line_model;
use pgml_editor::process_line::ProcessedLine;
use slint::Model;

/// 수학 이탤릭 블록의 시작 코드포인트(U+1D400). 이 이상은 치환 흔적으로 간주한다.
const MATH_ITALIC_BLOCK_START: u32 = 0x1D400;

fn span_with_flags(text: &str, bold: bool, italic: bool) -> PgmlSpan {
    // Why 비트필드인가: 서식 5종이 FormatFlags 하나로 통합됐다 (ADR-003 F6=A).
    let mut flags = pgml::span::FormatFlags::EMPTY;
    if bold {
        flags.insert(pgml::span::FormatFlags::BOLD);
    }
    if italic {
        flags.insert(pgml::span::FormatFlags::ITALIC);
    }
    PgmlSpan {
        text: text.to_string(),
        flags,
        has_color: false,
        color: String::new(),
        footnote: None,
    }
}

/// 모든 bool 필드를 기본값으로 둔 `ProcessedLine` 템플릿.
fn base_line(raw_span: PgmlSpan) -> ProcessedLine {
    ProcessedLine {
        rich_text: raw_span.text.clone(),
        clean_text: raw_span.text.clone(),
        spans: vec![raw_span],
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
        indent_level: 0,
        is_unordered_list: false,
        is_ordered_list: false,
        ordered_list_index: 0,
        is_blockquote: false,
    }
}

#[test]
fn test_italic_span_text_is_preserved_verbatim() {
    let original = "Hello World 가나다";
    let raw_lines = vec![format!("[I]{}[/I]", original)];
    let processed = vec![base_line(span_with_flags(original, false, true))];

    let model = document_to_line_model(&raw_lines, &processed);

    let line = model.row_data(0).expect("line 0 must exist");
    assert_eq!(line.spans.row_count(), 1, "span 1개가 전달되어야 한다");

    let span = line.spans.row_data(0).expect("span 0 must exist");
    assert!(
        span.flags & (pgml::span::FormatFlags::ITALIC.bits() as i32) != 0,
        "italic 비트는 유지되어야 한다"
    );
    assert_eq!(
        span.text.as_str(),
        original,
        "표시 텍스트가 원문과 달라짐 — 유니코드 이탤릭 치환 회귀"
    );
    assert!(
        span.text
            .chars()
            .all(|c| (c as u32) < MATH_ITALIC_BLOCK_START),
        "수학 이탤릭 문자(U+1D400+)가 출력에 섞여 있음: {:?}",
        span.text.as_str()
    );
}

#[test]
fn test_bold_italic_combination_keeps_raw_text() {
    let original = "Bold Italic mix 한글";
    let raw_lines = vec![format!("[B][I]{}[/I][/B]", original)];
    let processed = vec![base_line(span_with_flags(original, true, true))];

    let model = document_to_line_model(&raw_lines, &processed);
    let line = model.row_data(0).expect("line 0 must exist");
    let span = line.spans.row_data(0).expect("span 0 must exist");

    let bold_bit = pgml::span::FormatFlags::BOLD.bits() as i32;
    let italic_bit = pgml::span::FormatFlags::ITALIC.bits() as i32;
    assert_eq!(span.flags & (bold_bit | italic_bit), bold_bit | italic_bit);
    assert_eq!(span.text.as_str(), original);
}

#[test]
fn test_table_cell_span_text_is_preserved() {
    // 두 번째 호출 지점(표 셀 spans)도 동일 규칙을 지켜야 한다 (S4-2 계약).
    let original = "Cell Italic";
    let raw_lines = vec![format!("TL(\t{}\t)", original)];
    let mut line = base_line(span_with_flags("", false, false));
    line.spans.clear();
    line.is_table_content = true;
    line.is_table_start = true;
    line.table_title = "표".to_string();
    line.table_rows = vec![vec![CellData {
        text: original.to_string(),
        spans: vec![span_with_flags(original, false, true)],
    }]];

    let model = document_to_line_model(&raw_lines, &[line]);

    let line = model.row_data(0).expect("line 0 must exist");
    let row = line.table_rows.row_data(0).expect("row 0 must exist");
    let cell = row.cells.row_data(0).expect("cell 0 must exist");
    let span = cell.spans.row_data(0).expect("cell span 0 must exist");

    assert!(
        span.flags & (pgml::span::FormatFlags::ITALIC.bits() as i32) != 0,
        "셀 span 의 italic 비트가 유지되어야 한다"
    );
    assert_eq!(
        span.text.as_str(),
        original,
        "표 셀 표시 텍스트도 원문 그대로여야 한다"
    );
}
