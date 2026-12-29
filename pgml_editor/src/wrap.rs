//! 사전 계산 래핑 — 논리 라인(span 목록)을 시각 행 목록으로 분할한다 (ADR-S5 D2=A).
//!
//! # 계약 (`plans/sprint5_decision_record.md` §2.2)
//!
//! 1. **문자 보존:** 모든 입력 문자가 정확히 한 행에 한 번만 나타난다.
//! 2. **분할 단위:** span 경계와 문자 경계 양쪽을 지원한다(UTF-8 바이트 절단 금지).
//! 3. **스타일 복제:** 하나의 span 이 쪼개지면 각 조각이 동일한 스타일 필드를 갖는다.
//! 4. **예산 초과 문자:** 단일 문자 셀이 `budget` 보다 크면 그 문자만 단독 배치한다(무한 루프 금지).
//! 5. **빈 라인:** `spans` 가 비면 빈 행 1개를 반환해 라인 높이를 유지한다.
//! 6. **논리 라인 불변:** 래핑은 파생 데이터다. `ProcessedLine` 1개 = raw 1줄 매핑은 유지된다.
//! 7. **원본 보존:** `ProcessedLine.spans`/`clean_text` 는 변경하지 않는다.
//!
//! # 왜 Rust 인가
//!
//! 혼합 서식 라인을 단일 `Text` + 네이티브 `wrap` 으로 넘기면 스타일이 유실되고,
//! 하이라이트 배경·각주 상단첨자를 요소 단위로 그릴 수 없다(B안 기각 사유).
//! 사전 계산은 폰트·GPU 없이 결정적이어서 단위 테스트로 불변식을 고정할 수 있다.

use pgml::span::SpanData;

/// 한 시각 행(래핑 단위). Slint `WrappedRow` 와 1:1 대응한다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrappedRow {
    pub spans: Vec<SpanData>,
}

/// 초기 행 예산(문자 셀 단위). 후속 과제에서 실측 폭으로 정교화한다(범위 외).
pub(crate) const WRAP_CHARS_PER_ROW: usize = 80;

/// 예산 하한 — 깊이가 폭주해도 최소 가독 폭을 보장하는 방어값 (ADR-S6F §3.2).
pub(crate) const WRAP_MIN_CHARS_PER_ROW: usize = 20;

/// 표시 깊이를 반영한 래핑 예산.
///
/// Why: 들여쓰기 1단계마다 가용 폭이 줄어드는데 예산이 고정이면 깊은 중첩에서 우측으로 넘친다.
///      깊이 0 의 예산은 종전과 같은 80 이므로 기존 래핑 결과·테스트는 변하지 않는다 (ADR-S6F §3.2, F4).
pub fn wrap_budget_for(indent_level: u8) -> usize {
    WRAP_CHARS_PER_ROW
        .saturating_sub(2 * indent_level as usize)
        .max(WRAP_MIN_CHARS_PER_ROW)
}

/// 문자 1셀에 대응하는 픽셀 폭 — 본문 16px 폰트의 반각 셀 근사.
pub(crate) const CELL_WIDTH_PX: f32 = 8.0;

/// 중첩 1단계의 표시 들여쓰기 폭(px) — `Theme.indent-step` 과 같은 값(§1.5.8).
pub(crate) const INDENT_STEP_PX: f32 = 16.0;

/// 가용 본문 폭(px)에서 파생한 래핑 예산(문자 셀 수).
///
/// Why 폭 기반이어야 하는가: [`wrap_budget_for`] 의 80셀 고정 예산은 창 폭과 무관하다. 본문 열이
///      좁아지면(수동 검증: 열 폭 256px) 예산 80셀(≈640px)짜리 행이 컨테이너를 넘어 이웃 행과
///      수직 구분선 위로 칠해졌다. 폭을 알면 예산을 그 폭에 맞출 수 있다.
/// Why 상한을 그대로 두는가: 넓은 창에서는 종전과 **같은** 래핑 결과를 유지한다(회귀 0,
///      ADR-S6F §3.2 F4). 하한은 ADR 이 정한 가독 최소 폭이다(§1.5.8).
pub fn wrap_budget_for_width(indent_level: u8, content_width_px: f32) -> usize {
    let usable = content_width_px - indent_level as f32 * INDENT_STEP_PX;
    let cells = (usable.max(0.0) / CELL_WIDTH_PX).floor() as usize;
    cells.clamp(WRAP_MIN_CHARS_PER_ROW, WRAP_CHARS_PER_ROW)
}

/// 문자 1개의 셀 폭. 한글·CJK = 2, 탭 = 4, 그 외 = 1.
///
/// Breadcrumb: 비례폰트 실측 API 가 Slint 에 없으므로 동아시아 전각(Wide) 블록만 2셀로 근사한다.
const fn char_cells(c: char) -> usize {
    if c == '\t' {
        return 4;
    }
    // Wide/Fullwidth 근사: 한글 자모·음절, CJK 부수/통합/호환 한자, 히라가나·가타카나, 전각 형태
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

/// `text` 를 제외한 스타일 필드가 동일한지 비교한다.
///
/// Why: 같은 행에서 같은 스타일 조각을 병합해 span 폭 계산 횟수를 줄인다(렌더 결과 동일).
/// Why flags 비교로 축약됐나: 서식 5종이 단일 비트필드라 5항 비교가 1항이 된다 (ADR-003 `F6=A`).
fn same_style(a: &SpanData, b: &SpanData) -> bool {
    a.flags == b.flags
        && a.has_color == b.has_color
        && a.color == b.color
        && a.footnote == b.footnote
}

/// 논리 라인의 span 목록을 시각 행 목록으로 분할한다.
pub fn wrap_spans(spans: &[SpanData], budget: usize) -> Vec<WrappedRow> {
    // 예산 0 은 '문자마다 한 행' 으로 축퇴시켜 무한 루프를 막는다(계약 4).
    let budget = budget.max(1);

    let mut rows: Vec<WrappedRow> = Vec::new();
    let mut current: Vec<SpanData> = Vec::new();
    let mut used = 0usize;

    for span in spans {
        for ch in span.text.chars() {
            let width = char_cells(ch);

            // 예산 초과 → 현재 행을 확정하고 새 행에서 시작한다.
            // (used == 0 이면 예산보다 큰 문자라도 그 행에 단독 배치한다)
            if used > 0 && used + width > budget {
                rows.push(WrappedRow {
                    spans: std::mem::take(&mut current),
                });
                used = 0;
            }

            // 같은 스타일 조각이 행의 마지막이면 이어 붙인다(계약 1: 문자 보존).
            let merged = match current.last_mut() {
                Some(last) if same_style(last, span) => {
                    last.text.push(ch);
                    true
                }
                _ => false,
            };
            if !merged {
                let mut fragment = span.clone();
                fragment.text = String::with_capacity(4);
                fragment.text.push(ch);
                current.push(fragment);
            }

            used += width;

            // 예산 소진 → 즉시 행 종료(다음 문자는 다음 행 선두).
            if used >= budget {
                rows.push(WrappedRow {
                    spans: std::mem::take(&mut current),
                });
                used = 0;
            }
        }
    }

    if !current.is_empty() {
        rows.push(WrappedRow { spans: current });
    }

    // 계약 5: 빈 논리 라인도 1행을 차지해 줄 높이를 유지한다.
    if rows.is_empty() {
        rows.push(WrappedRow { spans: Vec::new() });
    }

    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(text: &str) -> SpanData {
        SpanData {
            text: text.to_string(),
            flags: pgml::span::FormatFlags::EMPTY,
            has_color: false,
            color: String::new(),
            footnote: None,
        }
    }

    fn row_text(row: &WrappedRow) -> String {
        row.spans.iter().map(|s| s.text.clone()).collect()
    }

    fn row_cells(row: &WrappedRow) -> usize {
        row.spans
            .iter()
            .flat_map(|s| s.text.chars())
            .map(char_cells)
            .sum()
    }

    /// 계약 1: 문자 분실·중복이 없고, 행 연결이 원본 연결과 일치한다.
    #[test]
    fn wrap_preserves_every_character() {
        let mut bold = span("가나다라 **bold** tail");
        bold.flags.insert(pgml::span::FormatFlags::BOLD);
        let plain = span(" 그 다음 문단 텍스트 very long tail €");
        let input = vec![bold, plain];

        let rows = wrap_spans(&input, 12);

        let joined: String = rows.iter().map(row_text).collect();
        let expected: String = input.iter().map(|s| s.text.clone()).collect();
        assert_eq!(joined, expected, "래핑이 문자를 분실/중복시켰다");
        assert!(rows.len() > 1, "예산 초과 입력은 2행 이상이어야 한다");
    }

    /// 계약 2: 긴 단일 span 도 문자 경계에서 잘리고, 행 셀 합이 예산을 넘지 않는다.
    #[test]
    fn wrap_splits_single_long_span_on_char_boundaries() {
        let input = vec![span("abcdefghijklmnopqrstuvwxyz0123456789")];
        let rows = wrap_spans(&input, 10);

        for row in &rows {
            assert!(row_cells(row) <= 10, "행 셀 폭이 예산을 초과했다: {row:?}");
            // UTF-8 문자 경계 보존 확인(문자 단위 슬라이스 가능)
            for s in &row.spans {
                assert!(s.text.is_char_boundary(0) && s.text.is_char_boundary(s.text.len()));
            }
        }
        assert_eq!(rows.len(), 4, "36자 / 예산 10 → 4행(10+10+10+6)");
    }

    /// 계약 3: 쪼개진 조각은 스타일 필드를 그대로 복제한다.
    #[test]
    fn wrap_clones_style_for_split_span() {
        let mut src = span("가나다라마바사아자차카타파하");
        src.flags.insert(
            pgml::span::FormatFlags::BOLD
                | pgml::span::FormatFlags::ITALIC
                | pgml::span::FormatFlags::HIGHLIGHT,
        );
        src.has_color = true;
        src.color = "red".to_string();
        src.footnote = Some(2);

        let rows = wrap_spans(&[src], 10);
        assert!(rows.len() > 1, "전각 2셀 × 13자 / 예산 10 → 3행 이상");

        for row in &rows {
            for s in &row.spans {
                assert!(
                    s.flags.contains(pgml::span::FormatFlags::BOLD)
                        && s.flags.contains(pgml::span::FormatFlags::ITALIC)
                        && s.flags.contains(pgml::span::FormatFlags::HIGHLIGHT)
                        && s.has_color
                );
                assert_eq!(s.color, "red");
                assert_eq!(s.footnote, Some(2), "각주 참조는 조각마다 유지되어야 한다");
            }
        }
    }

    /// 계약 4: 예산보다 큰 단일 문자도 단독 배치되어 무한 루프가 없다.
    #[test]
    fn wrap_oversized_char_gets_its_own_row() {
        let rows = wrap_spans(&[span("가a나")], 1);
        assert_eq!(rows.len(), 3);
        assert_eq!(row_text(&rows[0]), "가");
        assert_eq!(row_text(&rows[1]), "a");
        assert_eq!(row_text(&rows[2]), "나");
    }

    /// 계약 5: 빈 라인도 1행을 반환한다.
    #[test]
    fn wrap_empty_spans_yields_single_empty_row() {
        assert_eq!(wrap_spans(&[], 80).len(), 1);
        assert!(wrap_spans(&[], 80)[0].spans.is_empty());

        // 빈 텍스트 span 만 있는 경우도 동일
        let rows = wrap_spans(&[span("")], 80);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].spans.is_empty());
    }

    /// 셀 폭 규칙: 한글/CJK = 2, 탭 = 4, 그 외 = 1.
    #[test]
    fn char_width_rule_matches_contract() {
        assert_eq!(char_cells('a'), 1);
        assert_eq!(char_cells('가'), 2);
        assert_eq!(char_cells('漢'), 2);
        assert_eq!(char_cells('\t'), 4);
    }

    /// 예산 경계에서 정확히 채워지면 빈 행이 덧붙지 않는다.
    #[test]
    fn wrap_exact_budget_does_not_append_empty_row() {
        let rows = wrap_spans(&[span("가나다라다")], 10);
        assert_eq!(rows.len(), 1);
        assert_eq!(row_text(&rows[0]), "가나다라다");
    }

    // ── ADR-S6F §3.2: 깊이 반영 예산 ─────────────────────────────────────

    /// 깊이 0 의 예산은 종전과 같은 80 이다 — 기존 래핑 결과 불변.
    #[test]
    fn budget_depth_zero_matches_legacy() {
        assert_eq!(wrap_budget_for(0), WRAP_CHARS_PER_ROW);
        assert_eq!(wrap_budget_for(0), 80);
    }

    /// 깊이가 커지면 예산이 줄고, 하한 20 에서 멈춘다.
    /// 폭 기반 예산 — 좁은 열에서 줄고, 넓은 열에서는 종전 상한(80)으로 수렴한다.
    #[test]
    fn width_derived_budget_tracks_column_and_caps_at_legacy() {
        // 넓은 열: 상한 유지 → 기존 래핑 결과 불변(회귀 0)
        assert_eq!(wrap_budget_for_width(0, 960.0), WRAP_CHARS_PER_ROW);
        // 좁은 열: 폭 / 8px → 256px 는 32셀
        assert_eq!(wrap_budget_for_width(0, 256.0), 32);
        // 깊이만큼 들여쓰기 폭(16px/단계)을 먼저 뺀다
        assert_eq!(wrap_budget_for_width(2, 256.0), 28);
        // 하한은 ADR 가독 최소 폭
        assert_eq!(wrap_budget_for_width(0, 40.0), WRAP_MIN_CHARS_PER_ROW);
    }

    #[test]
    fn budget_decreases_with_depth_and_respects_floor() {
        assert_eq!(wrap_budget_for(1), 78);
        assert_eq!(wrap_budget_for(4), 72);
        assert_eq!(wrap_budget_for(30), WRAP_MIN_CHARS_PER_ROW);
        assert_eq!(wrap_budget_for(255), WRAP_MIN_CHARS_PER_ROW);
    }

    /// 같은 80셀 텍스트가 깊은 중첩에서 더 많은 행으로 분할된다(오버플로 방지).
    #[test]
    fn deeper_indent_yields_more_rows() {
        let input = vec![span(&"가".repeat(40))]; // 80 셀
        assert_eq!(wrap_spans(&input, wrap_budget_for(0)).len(), 1);
        assert_eq!(wrap_spans(&input, wrap_budget_for(4)).len(), 2);
        // 문자 보존 불변식은 깊이와 무관하게 유지된다(ADR-S5 §2.2-1).
        let joined: String = wrap_spans(&input, wrap_budget_for(4))
            .iter()
            .map(row_text)
            .collect();
        assert_eq!(joined, "가".repeat(40));
    }
}
