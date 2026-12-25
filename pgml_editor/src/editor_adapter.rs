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
use crate::wrap;
use slint::{Color, ModelRc, SharedVector, VecModel};
use std::rc::Rc;

// Slint-generated types from ui/editor.slint (available via slint::include_modules! in main.rs)
use crate::{LineData, RecentItem, SlintCell, SpanData, TableRow, WrappedRow};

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
    // 논리 라인 원본 spans — 줄 번호/캐럿 매핑과 빈-항목 판정의 기준으로 유지한다 (ADR-S5 §2.2-6).
    let slint_spans: Vec<SpanData> = info
        .map(|r_info| r_info.spans.iter().map(span_to_slint).collect())
        .unwrap_or_default();
    let slint_spans_model: ModelRc<SpanData> = Rc::new(VecModel::from(slint_spans)).into();

    // 사전 계산 래핑(ADR-S5 D2=A): 시각 행만 파생시키고 원본은 건드리지 않는다.
    // Bredcrumb: 예산은 표시 깊이를 반영한다 — 깊이 0 은 종전과 같은 80 (ADR-S6F §3.2, F4).
    let wrapped_rows: Vec<WrappedRow> = match info {
        Some(r_info) => wrap::wrap_spans(&r_info.spans, wrap::wrap_budget_for(r_info.indent_level))
            .into_iter()
            .map(|row| WrappedRow {
                spans: Rc::new(VecModel::from(
                    row.spans.iter().map(span_to_slint).collect::<Vec<SpanData>>(),
                ))
                .into(),
            })
            .collect(),
        // 처리 정보가 없는 라인은 행을 만들지 않는다 — 기존 렌더 경로(빈 라인)를 그대로 둔다.
        None => Vec::new(),
    };
    let slint_wrapped_rows: ModelRc<WrappedRow> = Rc::new(VecModel::from(wrapped_rows)).into();

    // Table rows 변환 (SlintCell with text + spans)
    let mut slint_table_rows: SharedVector<TableRow> = Default::default();
    if let Some(r_info) = info {
        for r in &r_info.table_rows {
            let mut slint_cells: SharedVector<SlintCell> = Default::default();
            for cell_data in r {
                let mut cell_spans: SharedVector<SpanData> = Default::default();
                // 표 셀도 본문과 동일 규칙(F4) — 래핑은 적용하지 않는다(결정 기록 R4).
                for span in &cell_data.spans {
                    cell_spans.push(span_to_slint(span));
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
        wrapped_rows: slint_wrapped_rows,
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
        // Why: 0 = 최상위 센티널. Slint 에 optional int 가 없어 0 을 그대로 사용한다 (ADR-S6 §2.2-4).
        indent_level: info.map(|x| x.indent_level as i32).unwrap_or(0),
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

/// 코어 [`pgml::span::SpanData`] 를 Slint `SpanData` 로 변환한다.
///
/// 본문 spans·래핑 행 spans·표 셀 spans 가 모두 이 함수를 경유하므로 필드 누락이 불가능하다 (D1 전파).
fn span_to_slint(span: &pgml::span::SpanData) -> SpanData {
    let slint_color = if span.has_color {
        parse_color_to_slint(&span.color)
    } else {
        Color::default()
    };
    let mut flags = span.flags;
    // Why OBLIQUE 비트를 세우는가: 내장/시스템 한글 폰트에는 이탤릭 자형이 없어 `font-italic`
    //      만으로는 한글이 기울지 않는다(수동 검증 MV-RD-01). 비라틴 이탤릭만 표시 계층에
    //      "합성 경사"로 위임한다 — 라틴은 실제 이탤릭 페이스가 있어 이중 기울임을 피한다.
    //      데이터 계층은 무변형이다(ADR-004 G7: 표시 문제는 표시 계층에서 해결).
    if span.flags.contains(pgml::span::FormatFlags::ITALIC) && !span.text.is_ascii() {
        flags.insert(pgml::span::FormatFlags::OBLIQUE);
    }
    SpanData {
        // Why: 원문 무변형 — 이탤릭은 Slint font-italic 에 위임한다 (S4-2 / ADR-004 G7).
        text: span.text.clone().into(),
        // Why 비트 정수 전달인가: 표면이 `flags & FormatFlags.*` 마스킹으로 단일 표현을
        //      유지한다 — bool 5필드 이중 표현 금지 (ADR-003 F4=A).
        flags: flags.bits() as i32,
        has_color: span.has_color,
        color: slint_color,
        // Why: Slint SpanData 에는 optional int 가 없다 → 0 = 각주 참조 없음 (ADR-S5 §2.1).
        footnote: span.footnote.unwrap_or(0) as i32,
    }
}

/// 색상 문자열을 Slint `Color`로 파싱한다.
///
/// # 표시 전용 계약 (WS6 #20)
///
/// 이 함수의 결과는 **화면 페인트에만** 쓰인다. 해석 실패 시 검정으로 폴백하는데, 그 폴백은
/// 원본 문서에 절대 반영되지 않는다 — 저장·복사·직렬화는 [`LineData::raw_text`] 원문을 쓰기
/// 때문이다. 여기서 문자열을 정규화(`to_lowercase`)하는 것도 비교용 사본일 뿐이며,
/// `pgml::span::SpanData.color` 는 무변형으로 유지된다(ADR-004 G8 은 렉서 책임).
///
/// Why 명시하는가: 폴백이 "문서를 바꾼다"고 오해하면 표시 로직이 데이터 경로로 새어든다.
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

/// 최근 문서 엔트리를 Slint `VecModel<RecentItem>` 로 변환한다 (S8-1 / ADR-S8 §2.1).
///
/// Why 표시명을 여기서 파생하는가: 저장 데이터는 경로·시각뿐이고(ADR-S8 §2.1), basename 추출은
/// 플랫폼 구분자 규칙(`Path`)이 필요하다. Slint 문자열 연산으로 쪼개면 Windows 경로에서 어긋난다.
pub fn recent_entries_to_model(entries: &[crate::recent::RecentEntry]) -> ModelRc<RecentItem> {
    let items: Vec<RecentItem> = entries
        .iter()
        .map(|entry| {
            let path = std::path::Path::new(&entry.path);
            // Why 폴백이 전체 경로인가: basename 이 없는 경로(루트 등)도 클릭 가능해야 한다.
            let file_name = path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or(entry.path.as_str());
            RecentItem {
                path: entry.path.clone().into(),
                file_name: file_name.into(),
            }
        })
        .collect();
    Rc::new(VecModel::from(items)).into()
}

#[cfg(test)]
mod display_only_color_tests {
    use super::{parse_color_to_slint, span_to_slint};

    /// 해석 불가한 색상은 검정으로 폴백하되 **패닉하지 않는다**(표시 계층은 실패해도 렌더 지속).
    #[test]
    fn invalid_color_falls_back_without_panic() {
        let black = slint::Color::from_argb_u8(255, 0, 0, 0);
        for bad in ["", "not-a-color", "#12", "rgb(1,2)", "rgb(a,b,c)"] {
            assert_eq!(
                parse_color_to_slint(bad),
                black,
                "`{bad}` 는 표시 폴백(검정)이어야 한다"
            );
        }
    }

    /// 색이 잘못돼도 **텍스트는 원문 그대로** 전달된다 — 표시 전용 변환이 데이터를 오염시키지 않는다.
    #[test]
    fn invalid_color_never_mutates_span_text() {
        let span = pgml::span::SpanData {
            text: "원문 그대로".to_string(),
            flags: pgml::span::FormatFlags::EMPTY,
            has_color: true,
            // 범위 초과(300) → u8 파싱 실패 → 0 폴백 경로를 탄다.
            color: "RGB(300,0,0)".to_string(),
            footnote: None,
        };
        let slint_span = span_to_slint(&span);
        assert_eq!(
            slint_span.text.as_str(),
            "원문 그대로",
            "색 변환이 텍스트를 변형하면 복사·저장이 오염된다"
        );
        assert!(slint_span.has_color, "색 속성 자체는 유지된다");
    }
}

#[cfg(test)]
mod recent_adapter_tests {
    use super::recent_entries_to_model;
    use crate::recent::RecentEntry;
    use slint::Model;

    fn entry(path: &str) -> RecentEntry {
        RecentEntry {
            path: path.to_string(),
            opened_at_ms: 1,
        }
    }

    #[test]
    fn derives_display_name_from_path() {
        let model = recent_entries_to_model(&[entry("/docs/report.pgml")]);
        assert_eq!(model.row_count(), 1);
        let item = model.row_data(0).expect("row 0");
        assert_eq!(item.file_name, "report.pgml");
        assert_eq!(item.path, "/docs/report.pgml", "전체 경로는 툴팁/식별용으로 보존");
    }

    #[test]
    fn empty_input_produces_empty_model() {
        let model = recent_entries_to_model(&[]);
        assert_eq!(model.row_count(), 0, "빈 목록은 빈 모델(빈 상태 문구 분기 근거)");
    }
}
