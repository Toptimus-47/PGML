//! S5-6 회귀 테스트 — 사전 계산 래핑(ADR-S5 D2=A)이 Slint 모델까지 문자 보존 불변식을 유지한다.
//!
//! 계약 출처: `plans/sprint5_decision_record.md` §2.2.
//! 어댑터(`document_to_line_model`)가 만든 `wrapped_rows` 는
//! ① 행 연결이 논리 라인의 텍스트 연결과 일치하고,
//! ② 예산(문자 셀) 안에서 분할되며,
//! ③ 쪼개진 조각이 스타일을 유지하고,
//! ④ 빈 라인은 최소 1행을 갖는다.

use pgml::span::SpanData as PgmlSpan;
use pgml_editor::editor_adapter::document_to_line_model;
use pgml_editor::process_line::ProcessedLine;
use slint::Model;

fn span(text: &str, bold: bool) -> PgmlSpan {
    // Why 비트필드인가: 서식 5종이 FormatFlags 하나로 통합됐다 (ADR-003 F6=A).
    let mut flags = pgml::span::FormatFlags::EMPTY;
    if bold {
        flags.insert(pgml::span::FormatFlags::BOLD);
    }
    PgmlSpan {
        text: text.to_string(),
        flags,
        has_color: false,
        color: String::new(),
        footnote: None,
    }
}

fn line_with(spans: Vec<PgmlSpan>) -> ProcessedLine {
    let clean: String = spans.iter().map(|s| s.text.clone()).collect();
    ProcessedLine {
        rich_text: clean.clone(),
        clean_text: clean,
        spans,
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

fn char_cells(c: char) -> usize {
    if c == '\t' {
        return 4;
    }
    match c as u32 {
        0x1100..=0x115F
        | 0x2E80..=0x303E
        | 0x3041..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE6F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x20000..=0x3FFFD => 2,
        _ => 1,
    }
}

#[test]
fn long_line_is_split_into_multiple_rows_without_losing_characters() {
    let korean = "가나다라마바사아자차카타파하".repeat(6); // 13 × 6 = 78자(전각)
    let latin = " tail-text-with-ascii-only-characters";
    let processed = vec![line_with(vec![
        span(&korean, true),
        span(latin, false),
    ])];
    let raw_lines = vec!["(raw)".to_string()];

    let model = document_to_line_model(&raw_lines, &processed);
    let line = model.row_data(0).expect("line 0 must exist");

    assert!(
        line.wrapped_rows.row_count() > 1,
        "긴 문단이 2행 이상으로 래핑되어야 한다 (실제 {}행)",
        line.wrapped_rows.row_count()
    );

    let mut joined = String::new();
    for r in 0..line.wrapped_rows.row_count() {
        let row = line.wrapped_rows.row_data(r).expect("row must exist");
        assert!(row.spans.row_count() > 0, "빈 행이 중간에 생성되었다");
        for i in 0..row.spans.row_count() {
            let s = row.spans.row_data(i).expect("span must exist");
            joined.push_str(s.text.as_str());
        }
    }
    assert_eq!(
        joined,
        format!("{korean}{latin}"),
        "래핑이 문자를 분실/중복시켰다 (계약 §2.2-1)"
    );

    // 논리 라인 원본은 보존된다 (계약 §2.2-7).
    assert_eq!(line.spans.row_count(), 2);
    assert_eq!(line.clean_text.as_str(), format!("{korean}{latin}"));
}

#[test]
fn every_wrapped_row_stays_within_char_budget() {
    let text = "abc 가나다라 漢字 text\twith-tab and more latin characters";
    let processed = vec![line_with(vec![span(text, false)])];
    let raw_lines = vec!["(raw)".to_string()];

    let model = document_to_line_model(&raw_lines, &processed);
    let line = model.row_data(0).expect("line 0 must exist");

    for r in 0..line.wrapped_rows.row_count() {
        let row = line.wrapped_rows.row_data(r).expect("row must exist");
        let mut cells = 0usize;
        let mut chars = 0usize;
        for i in 0..row.spans.row_count() {
            let s = row.spans.row_data(i).expect("span must exist");
            chars += s.text.chars().count();
            cells += s.text.chars().map(char_cells).sum::<usize>();
        }
        // 단일 문자 과예산 배치는 이 입력에 없다(탭 4 ≤ 80).
        assert!(cells <= 80, "행 셀 폭 {cells} 이 예산 80 을 초과했다");
        assert!(chars > 0, "빈 행이 생성되었다");
    }
}

#[test]
fn split_fragments_keep_style_flags() {
    let text = "가".repeat(60); // 120셀 → 최소 2행
    let mut styled = span(&text, true);
    styled.flags.insert(
        pgml::span::FormatFlags::UNDERLINE | pgml::span::FormatFlags::HIGHLIGHT,
    );
    styled.footnote = Some(7);
    let processed = vec![line_with(vec![styled])];
    let raw_lines = vec!["(raw)".to_string()];

    let model = document_to_line_model(&raw_lines, &processed);
    let line = model.row_data(0).expect("line 0 must exist");
    assert!(line.wrapped_rows.row_count() >= 2);

    for r in 0..line.wrapped_rows.row_count() {
        let row = line.wrapped_rows.row_data(r).expect("row must exist");
        for i in 0..row.spans.row_count() {
            let s = row.spans.row_data(i).expect("span must exist");
            // Slint 측 수신 값은 int 비트다 — 값 정본은 코어 `FormatFlags` 의 bits() 다.
            let b = pgml::span::FormatFlags::BOLD.bits() as i32;
            let u = pgml::span::FormatFlags::UNDERLINE.bits() as i32;
            let h = pgml::span::FormatFlags::HIGHLIGHT.bits() as i32;
            assert_eq!(s.flags & (b | u | h), b | u | h, "스타일이 유실되었다");
            assert_eq!(s.footnote, 7, "각주 참조 번호가 유실되었다");
        }
    }
}

#[test]
fn empty_line_keeps_single_empty_row() {
    let processed = vec![line_with(Vec::new())];
    let raw_lines = vec![String::new()];

    let model = document_to_line_model(&raw_lines, &processed);
    let line = model.row_data(0).expect("line 0 must exist");

    assert_eq!(
        line.wrapped_rows.row_count(),
        1,
        "빈 라인도 높이 유지를 위해 1행을 가져야 한다 (계약 §2.2-5)"
    );
    let row = line.wrapped_rows.row_data(0).expect("row must exist");
    assert_eq!(row.spans.row_count(), 0);
}
