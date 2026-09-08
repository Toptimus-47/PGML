//! UI 어댑터 — `Vec<ProcessedLine>`을 Slint `VecModel<LineData>`로 변환 (`pgml-editor-adapter-001`).
//!
//! [`UIRenderer`](pgml_editor::parser::ui_renderer::UIRenderer)가 생성한 출력을
//! Slint UI에서 사용하는 [`LineData`] 모델로 변환한다.
//!
//! # 사용 (`main.rs`)
//!
//! ```ignore
//! mod editor_adapter;
//! use editor_adapter::document_to_line_model;
//!
//! let renderer = pgml_editor::parser::ui_renderer::UIRenderer;
//! let processed = renderer.render(&doc)?;
//! let model = document_to_line_model(&raw_lines, &processed);
//! ui.set_document_lines(model.into());
//! ```

use crate::process_line::ProcessedLine;
use slint::{Color, ModelRc, SharedVector, VecModel};
use std::rc::Rc;

// Slint-generated types from ui/editor.slint (available via slint::include_modules! in main.rs)
use crate::{LineData, SlintCell, SpanData, TableRow};

/// `ProcessedLine` 벡터를 Slint `VecModel<LineData>`로 변환한다.
///
/// `raw_lines`는 현재 편집 중인 원시 텍스트 라인들이다.
/// `processed_lines`는 [`UIRenderer`]가 AST에서 생성한 라인 정보이다.
/// 두 길이가 다를 경우(각주 등으로 인해 렌더러가 더 많은 라인을 생성한 경우)
/// 긴 쪽에 맞춰 확장된다.
pub fn document_to_line_model(
    raw_lines: &[String],
    processed_lines: &[ProcessedLine],
) -> ModelRc<LineData> {
    let model = Rc::new(VecModel::from(Vec::<LineData>::new()));
    let max_len = std::cmp::max(raw_lines.len(), processed_lines.len());

    for i in 0..max_len {
        let raw = raw_lines.get(i).cloned().unwrap_or_default();
        let info = processed_lines.get(i);

        let line_data = processed_line_to_line_data(&raw, info);
        model.push(line_data);
    }

    ModelRc::from(model)
}

/// 단일 `ProcessedLine` (Option)을 Slint `LineData`로 변환한다.
fn processed_line_to_line_data(raw: &str, info: Option<&ProcessedLine>) -> LineData {
    // Span 변환
    let mut slint_spans: SharedVector<SpanData> = Default::default();
    if let Some(r_info) = info {
        for span in &r_info.spans {
            let slint_color = if span.has_color {
                parse_color_to_slint(&span.color)
            } else {
                Color::default()
            };
            let display_text = if span.italic {
                to_unicode_italic(&span.text)
            } else {
                span.text.clone()
            };
            slint_spans.push(SpanData {
                text: display_text.into(),
                bold: span.bold,
                italic: span.italic,
                underline: span.underline,
                strikethrough: span.strikethrough,
                has_color: span.has_color,
                color: slint_color,
            });
        }
    }
    let slint_spans_model: ModelRc<SpanData> =
        Rc::new(VecModel::from(slint_spans.to_vec())).into();

    // Table rows 변환 (SlintCell with text + spans)
    let mut slint_table_rows: SharedVector<TableRow> = Default::default();
    if let Some(r_info) = info {
        for r in &r_info.table_rows {
            let mut slint_cells: SharedVector<SlintCell> = Default::default();
            for cell_data in r {
                let mut cell_spans: SharedVector<SpanData> = Default::default();
                for span in &cell_data.spans {
                    let slint_color = if span.has_color {
                        parse_color_to_slint(&span.color)
                    } else {
                        Color::default()
                    };
                    let display_text = if span.italic {
                        to_unicode_italic(&span.text)
                    } else {
                        span.text.clone()
                    };
                    cell_spans.push(SpanData {
                        text: display_text.into(),
                        bold: span.bold,
                        italic: span.italic,
                        underline: span.underline,
                        strikethrough: span.strikethrough,
                        has_color: span.has_color,
                        color: slint_color,
                    });
                }
                slint_cells.push(SlintCell {
                    text: cell_data.text.clone().into(),
                    spans: Rc::new(VecModel::from(cell_spans.to_vec())).into(),
                });
            }
            slint_table_rows.push(TableRow {
                cells: Rc::new(VecModel::from(slint_cells.to_vec())).into(),
            });
        }
    }
    let slint_table_rows: ModelRc<TableRow> =
        Rc::new(VecModel::from(slint_table_rows.to_vec())).into();

    LineData {
        raw_text: raw.to_string().into(),
        clean_text: info.map(|x| x.clean_text.as_str()).unwrap_or("").into(),
        rich_text: info.map(|x| x.rich_text.as_str()).unwrap_or("").into(),
        spans: slint_spans_model,
        header_level: info.map(|x| x.header_level).unwrap_or(0),
        is_special: info.map(|x| x.is_special).unwrap_or(false),
        is_comment: info.map(|x| x.is_comment).unwrap_or(false),
        is_table_content: info.map(|x| x.is_table_content).unwrap_or(false),
        is_table_start: info.map(|x| x.is_table_start).unwrap_or(false),
        is_code_start: info.map(|x| x.is_code_start).unwrap_or(false),
        is_code_content: info.map(|x| x.is_code_content).unwrap_or(false),
        is_hr: info.map(|x| x.is_hr).unwrap_or(false),
        is_unordered_list: info.map(|x| x.is_unordered_list).unwrap_or(false),
        is_ordered_list: info.map(|x| x.is_ordered_list).unwrap_or(false),
        ordered_list_index: info.map(|x| x.ordered_list_index).unwrap_or(0),
        is_blockquote: info.map(|x| x.is_blockquote).unwrap_or(false),
        table_title: info
            .map(|x| x.table_title.clone())
            .unwrap_or_default()
            .into(),
        table_rows: slint_table_rows,
        code_content: info
            .map(|x| x.code_content.clone())
            .unwrap_or_default()
            .into(),
    }
}

/// ASCII 텍스트를 유니코드 수학 이탤릭 글자로 변환한다.
///
/// italic span을 Slint 폰트 스타일 없이 시각적으로 구분하기 위한 표시용 변환이다.
/// 영문자만 변환하고 나머지 문자(공백, 숫자, 한글, 기호)는 그대로 둔다.
fn to_unicode_italic(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        out.push(match c {
            'a'..='z' => char::from_u32(0x1D44E + (c as u32 - 'a' as u32)).unwrap_or(c),
            'A'..='Z' => char::from_u32(0x1D434 + (c as u32 - 'A' as u32)).unwrap_or(c),
            _ => c,
        });
    }
    out
}

/// 색상 문자열을 Slint `Color`로 파싱한다.
fn parse_color_to_slint(c: &str) -> Color {
    let c = c.trim().to_lowercase();
    if c.starts_with("rgb(") && c.ends_with(')') {
        let parts: Vec<&str> = c[4..c.len() - 1].split(',').collect();
        if parts.len() == 3 {
            let r = parts[0].trim().parse().unwrap_or(0);
            let g = parts[1].trim().parse().unwrap_or(0);
            let b = parts[2].trim().parse().unwrap_or(0);
            return Color::from_argb_u8(255, r, g, b);
        }
    } else if c.starts_with('#') {
        if c.len() == 7
            && let Ok(r) = u8::from_str_radix(&c[1..3], 16)
            && let Ok(g) = u8::from_str_radix(&c[3..5], 16)
            && let Ok(b) = u8::from_str_radix(&c[5..7], 16)
        {
            return Color::from_argb_u8(255, r, g, b);
        }
    } else {
        match c.as_str() {
            "red" => return Color::from_argb_u8(255, 255, 0, 0),
            "green" => return Color::from_argb_u8(255, 0, 255, 0),
            "blue" => return Color::from_argb_u8(255, 0, 0, 255),
            "black" => return Color::from_argb_u8(255, 0, 0, 0),
            "white" => return Color::from_argb_u8(255, 255, 255, 255),
            "yellow" => return Color::from_argb_u8(255, 255, 255, 0),
            "cyan" => return Color::from_argb_u8(255, 0, 255, 255),
            "magenta" => return Color::from_argb_u8(255, 255, 0, 255),
            _ => {}
        }
    }
    Color::from_argb_u8(255, 0, 0, 0)
}
