//! AST → UI(Vec<ProcessedLine>) 렌더러 (`pgml-renderer-ui-001`).
//!
//! AST [`Document`](pgml::ast::Document)를 Slint UI에서 사용하는
//! [`ProcessedLine`](crate::process_line::ProcessedLine) 목록으로 변환한다.
//!
//! # 라인 매핑 전략
//!
//! [`render_with_raw_lines()`](UIRenderer::render_with_raw_lines)는 raw_lines의 각 라인에
//! 정확히 하나의 `ProcessedLine`을 매핑한다. 이렇게 하면 raw_lines와 processed_lines의 길이가
//! 항상 일치하여 UI에서 줄 밀림이 발생하지 않는다.
//!
//! 블록별 라인 소비 규칙:
//! - Heading(h1~h6) → 1라인
//! - Paragraph → SourceSpan.start_line 기준 분할 (n줄 → n라인)
//! - CodeBlock → 1라인 (코드는 code_content에 저장)
//! - BlockQuote → 자식 블록 수만큼
//! - List → 항목 수만큼
//! - Table → [TL] 1 + 데이터 rows + [/TBL] 1 = 2 + rows.len()
//! - HorizontalRule → 1라인
//! - Footnote → 1라인
//!
//! # 단일 진입점 (S5-2)
//!
//! [`render_with_raw_lines()`](UIRenderer::render_with_raw_lines)가 **유일한 공개 렌더 경로**다.
//! 과거의 AST-only 경로(`impl Renderer for UIRenderer` → `ui::block_to_lines` → 개별 `*_to_lines`)는
//! 운영 코드에서 호출되지 않아 제거했다. 이유: 같은 블록을 두 규칙으로 렌더하면 계약 변경 시
//! 수정면적이 배가 되고, 두 경로의 출력이 갈라질 위험이 있다.

use crate::process_line::ProcessedLine;
use pgml::ast::{Block, BlockType, Document, InlineSpan};
use pgml::lexer::{ColorVal, SpanAttr};
use pgml::renderer::SpanData;
use pgml::span::FormatFlags;

/// AST → `Vec<ProcessedLine>` 변환기.
pub struct UIRenderer;

impl UIRenderer {
    /// raw_lines의 각 라인에 정확히 하나의 `ProcessedLine`을 매핑한다.
    ///
    /// 각 raw_line을 해당 AST 블록에 SourceSpan.start_line 기준으로 매핑한다.
    /// 블록이 없는 라인(빈 줄, 주석 등)은 기본 ProcessedLine으로 채워,
    /// raw_lines와 반환값의 길이가 항상 일치한다.
    pub fn render_with_raw_lines(
        &self,
        doc: &Document,
        raw_lines: &[String],
    ) -> Vec<ProcessedLine> {
        let mut lines: Vec<ProcessedLine> = Vec::new();
        let mut next_free_line: usize = 0; // start_line=0 블록을 위한 순차 위치

        // 블록별 시작 라인 결정: SourceSpan.start_line 우선, 없으면 순차 배치
        struct BlockPos {
            start_line: usize, // 1-based raw line number
            count: usize,
        }
        let mut positions: Vec<BlockPos> = Vec::with_capacity(doc.blocks.len());

        for block in &doc.blocks {
            let count = block_raw_line_count(block);
            let sl = block.span.start_line as usize;
            let start_line = if sl > 0 && sl <= raw_lines.len() {
                sl
            } else {
                // start_line=0 (programmatic): 다음 사용 가능한 위치에 배치
                next_free_line + 1
            };
            positions.push(BlockPos { start_line, count });
            next_free_line = start_line + count - 1;
        }

        // raw_lines를 순회하며 각 라인에 ProcessedLine 매핑
        let mut line_no: usize = 0; // 0-based
        let mut bi: usize = 0; // block index

        while line_no < raw_lines.len() {
            let current_1based = line_no + 1;

            // WS3-b: 시작 라인이 현재 위치보다 과거인 블록은 소비하고 건너뛴다.
            // Why: 블록 라인 수 계산이 실제와 어긋나 start_line이 과거가 되면, 정확 일치 비교로는
            //      bi가 정체되어 이후 모든 블록이 렌더링되지 않는다. 과거 블록을 버려 파이프라인을
            //      계속 진행하고, 해당 raw 라인은 아래 else 분기에서 빈 라인으로 보존된다.
            while bi < positions.len() && positions[bi].start_line < current_1based {
                bi += 1;
            }

            // 현재 라인이 블록의 시작 라인인지 확인
            if bi < positions.len() && positions[bi].start_line == current_1based {
                let count = positions[bi].count;
                // Why: 최상위 블록의 깊이는 0 — 중첩 깊이는 렌더 재귀에서만 증가한다 (ADR-S6 §2.2-4).
                let mut block_lines =
                    block_to_lines_with_raw(&doc.blocks[bi], raw_lines, line_no, count, 0);

                // count보다 부족한 경우 빈 줄로 채움
                while block_lines.len() < count {
                    let offset = block_lines.len();
                    let raw = raw_lines.get(line_no + offset).cloned().unwrap_or_default();
                    block_lines.push(empty_processed_line(&raw));
                }

                // count보다 많은 경우 자름
                block_lines.truncate(count);

                lines.append(&mut block_lines);
                line_no += count;
                bi += 1;
            } else {
                // 블록에 속하지 않는 라인 (빈 줄, 주석 등)
                lines.push(unmapped_line(&raw_lines[line_no]));
                line_no += 1;
            }
        }

        // Why 라인 목록이 완성된 뒤인가: 각주 본문은 문서 단위 정보(`BlockType::Footnote` 블록)라
        //   문단 렌더러 안에서는 알 수 없고, 각주 블록 자체는 `start_line=0` 이라 raw 1:1 매핑
        //   범위 밖이다(그래서 종전에는 본문이 화면에서 사라졌다).
        attach_footnote_bodies(&mut lines, doc);

        lines
    }

    /// 파싱 실패 시 사용하는 **원문 보존 폴백** — 모든 라인을 평문 span 으로 유지한다.
    ///
    /// # 왜 필요한가
    ///
    /// 종전 실패 경로는 빈 `Document` 를 렌더했다. 그러면 `render_with_raw_lines()` 가 모든
    /// 라인을 빈 `ProcessedLine` 으로 만들고, Slint 는 span 이 없는 라인을 아무것도 그리지 않아
    /// **문서 전체가 화면에서 사라졌다**(수동 검증: "파싱 오류 시 전 라인 표시 소실").
    /// 편집 중 일시적 문법 오류는 정상 상태이므로, 화면은 항상 원문을 보여 주고 편집 가능해야 한다.
    pub fn render_raw_fallback(&self, raw_lines: &[String]) -> Vec<ProcessedLine> {
        raw_lines.iter().map(|raw| mapped_raw_line(raw)).collect()
    }
}

/// 원문 라인을 **평문 한 span** 으로 표현한다(태그 강조 없음).
///
/// Why: 파싱이 불가능한 상태에서도 사용자는 자신이 입력한 줄을 보고 수정할 수 있어야 한다 —
///      표시 계층이 데이터를 버리면 편집 경로 자체가 끊긴다.
fn mapped_raw_line(raw: &str) -> ProcessedLine {
    let mut line = empty_processed_line(raw);
    line.rich_text = raw.to_string();
    if !raw.is_empty() {
        line.spans = vec![SpanData {
            text: raw.to_string(),
            flags: FormatFlags::EMPTY,
            has_color: false,
            color: String::new(),
            footnote: None,
        }];
    }
    line
}

/// 블록 매핑이 없는 라인(빈 줄·주석)의 표시 표현.
///
/// Why 주석을 특별 취급하는가: 주석은 AST 블록을 만들지 않으므로 종전엔 span 이 비어
///      화면에서 사라졌다. `is_comment` 를 세워야 Slint 의 주석 렌더 분기가 살아난다 (MV-RD-06).
fn unmapped_line(raw: &str) -> ProcessedLine {
    if raw.trim_start().starts_with("//") {
        let mut line = empty_processed_line(raw);
        line.is_comment = true;
        line.rich_text = raw.to_string();
        return line;
    }
    mapped_raw_line(raw)
}

/// 각주 참조 스팬 **뒤에** 각주 본문을 이어 붙인다 (D1=A — 문단 인라인 표시).
///
/// # 계약
/// - 마커 스팬: `text == ""` + `footnote == Some(n)` (파서가 만드는 원형 그대로)
/// - 본문 스팬: `text == " " + 본문` + `footnote == Some(n)` (이 함수가 추가)
///
/// Why `footnote` 를 본문 스팬에도 싣는가: 표시 계층이 `text` 유무만으로 마커(`[n]` 상단첨자)와
///      본문(작은 글씨)을 구분할 수 있어 `SpanData` 필드를 늘리지 않아도 된다.
/// Why `clean_text` 도 함께 늘리는가: `clean_text == 스팬 텍스트 연결` 불변식을 유지해야
///      스팬이 빈 줄의 폴백 렌더·주석 표시가 어긋나지 않는다.
fn attach_footnote_bodies(lines: &mut [ProcessedLine], doc: &Document) {
    let bodies = footnote_bodies(doc);
    if bodies.is_empty() {
        return;
    }

    for line in lines.iter_mut() {
        let has_ref = line.spans.iter().any(|s| {
            s.footnote
                .is_some_and(|i| (i as usize) <= bodies.len() && i > 0)
        });
        if !has_ref {
            continue;
        }

        let spans = std::mem::take(&mut line.spans);
        let mut out: Vec<SpanData> = Vec::with_capacity(spans.len() + 1);
        let mut added = String::new();
        for span in spans {
            // Why 이동 전에 판정하나: 마커는 빈 텍스트, 본문은 텍스트가 있는 스팬이다.
            let is_marker = span.text.is_empty();
            let idx = span.footnote;
            out.push(span);
            if is_marker
                && let Some(i) = idx
                && let Some(body) = bodies.get((i - 1) as usize)
            {
                let text = format!(" {}", body);
                added.push_str(&text);
                out.push(SpanData {
                    text,
                    flags: FormatFlags::EMPTY,
                    has_color: false,
                    color: String::new(),
                    footnote: Some(i),
                });
            }
        }
        line.spans = out;
        line.clean_text.push_str(&added);
    }
}

/// 문서의 각주 본문을 `FootnoteRef` 번호 순(1-based)으로 모은다.
///
/// 라벨이 있으면 `[라벨] ` 접두로 병기한다 — 원문 `[fn 반올림]` 의 작성자 의도를 보존한다.
fn footnote_bodies(doc: &Document) -> Vec<String> {
    doc.blocks
        .iter()
        .filter_map(|b| match &b.kind {
            BlockType::Footnote { label, children } => {
                let mut text = String::new();
                if let Some(l) = label {
                    text.push('[');
                    text.push_str(l);
                    text.push_str("] ");
                }
                for child in children {
                    if let BlockType::Paragraph { inline } = &child.kind {
                        for s in inline {
                            text.push_str(&s.text);
                        }
                    }
                }
                Some(text.trim().to_string())
            }
            _ => None,
        })
        .collect()
}

/// 블록이 raw_lines에서 차지하는 라인 수를 반환한다.
fn block_raw_line_count(block: &Block) -> usize {
    crate::ui::block_raw_line_count(block)
}

/// 블록이 차지하는 raw_lines 범위의 각 라인에 대해 ProcessedLine을 생성한다.
fn block_to_lines_with_raw(
    block: &Block,
    raw_lines: &[String],
    raw_idx: usize,
    count: usize,
    depth: u8,
) -> Vec<ProcessedLine> {
    let raw =
        |offset: usize| -> String { raw_lines.get(raw_idx + offset).cloned().unwrap_or_default() };
    crate::ui::render_block_with_raw(block, &raw, count, depth)
}

/// 기본값으로 채워진 빈 ProcessedLine을 생성한다.
pub(crate) fn empty_processed_line(clean_text: &str) -> ProcessedLine {
    ProcessedLine {
        rich_text: String::new(),
        clean_text: clean_text.to_string(),
        spans: Vec::new(),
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
        is_unordered_list: false,
        is_ordered_list: false,
        ordered_list_index: 0,
        is_blockquote: false,
        indent_level: 0,
    }
}

/// InlineSpan 벡터를 SourceSpan.start_line 기준으로 여러 그룹으로 분할한다.
pub(crate) fn split_inline_by_lines(inline: &[InlineSpan]) -> Vec<Vec<InlineSpan>> {
    if inline.is_empty() {
        return Vec::new();
    }

    let mut groups: Vec<Vec<InlineSpan>> = Vec::new();
    let mut current: Vec<InlineSpan> = Vec::new();
    let mut last_line: u32 = 0;

    for span in inline {
        let sl = span.span.start_line;
        if sl != 0 && sl != last_line && !current.is_empty() {
            groups.push(std::mem::take(&mut current));
        }
        current.push(span.clone());
        if sl != 0 {
            last_line = sl;
        }
    }
    if !current.is_empty() {
        groups.push(current);
    }

    // 각 그룹 끝의 공백 줄바꿈 마커 제거
    // Why `attrs.is_empty()` 조건이 필요한가: 파서는 각주 참조를 `text=""` + `FootnoteRef` 스팬으로
    //   만든다(§1.8). 텍스트가 비었다는 이유만으로 잘라 버리면 줄 끝 각주(`…했다.[fn]…[/fn]`)의
    //   상단첨자 마커가 항상 사라진다 — `SpanData.footnote` 렌더 분기가 결코 실행되지 않는다.
    //   줄바꿈 마커는 "서식 없는 공백 스팬"이므로 서식/각주가 실린 스팬은 보존한다.
    for group in &mut groups {
        while let Some(last) = group.last() {
            if last.attrs.is_empty() && last.text.trim().is_empty() && group.len() > 1 {
                group.pop();
            } else {
                break;
            }
        }
    }
    groups.retain(|g| !g.is_empty());
    groups
}

/// `SpanAttr` 벡터를 `SpanData` 목록으로 변환한다.
pub(crate) fn inline_spans_to_span_data(inline: &[InlineSpan]) -> Vec<SpanData> {
    inline
        .iter()
        .map(|s| {
            // Why 단일 비트필드인가: 서식 5종은 FormatFlags 하나로 표현한다 (ADR-003 F6=A).
            //      Sprint 5 이전에는 Highlight/FootnoteRef 를 버려 UI에 표현되지 않았다 (ADR-S5 D1=A).
            let mut flags = FormatFlags::EMPTY;
            let mut has_color = false;
            let mut color = String::new();
            let mut footnote: Option<u32> = None;

            for attr in &s.attrs {
                match attr {
                    SpanAttr::Bold => flags.insert(FormatFlags::BOLD),
                    SpanAttr::Italic => flags.insert(FormatFlags::ITALIC),
                    SpanAttr::Underline => flags.insert(FormatFlags::UNDERLINE),
                    SpanAttr::Strikethrough => flags.insert(FormatFlags::STRIKETHROUGH),
                    SpanAttr::Highlight => flags.insert(FormatFlags::HIGHLIGHT),
                    SpanAttr::Color(cv) => {
                        has_color = true;
                        color = color_val_to_string(cv);
                    }
                    SpanAttr::FootnoteRef(idx) => footnote = Some(*idx),
                    SpanAttr::Link(_) | SpanAttr::Image { .. } => {}
                }
            }

            SpanData {
                text: s.text.clone(),
                flags,
                has_color,
                color,
                footnote,
            }
        })
        .collect()
}

/// `ColorVal`을 CSS 스타일 색상 문자열로 변환한다.
///
/// Why `Hex` 에 `#` 를 다시 붙이지 않는가: 렉서가 정규화한 `ColorVal::Hex` 는 접두 `#` 를
/// **이미 포함**한다(§2.6 `[C=#ff0000]` → `Hex("#ff0000")`). 접두를 또 붙이면 `##087F68` 이
/// 되어 소비 측 파서(`len()==7` HEX 조건)가 전부 실패하고 색이 검정으로 폴백한다.
fn color_val_to_string(cv: &ColorVal) -> String {
    match cv {
        ColorVal::Named(name) => name.clone(),
        ColorVal::Hex(hex) => hex.clone(),
        ColorVal::Rgb(r, g, b) => format!("rgb({},{},{})", r, g, b),
        ColorVal::Cmyk(c, m, y, k) => cmyk_to_css(*c, *m, *y, *k),
    }
}

/// CMYK(0~100) → CSS `rgb()` 문자열.
///
/// Why 변환인가: CSS 에 `cmyk()` 함수가 없다. 문자열을 그대로 넘기면 유효성 검사에서 탈락해
/// `[C(0,75,90,20)]` 같은 CMYK 색이 통째로 사라진다(§2.6 은 CMYK 를 1급 문법으로 규정).
fn cmyk_to_css(c: u8, m: u8, y: u8, k: u8) -> String {
    let (r, g, b) = pgml::renderer::cmyk_to_rgb(c, m, y, k);
    format!("rgb({},{},{})", r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pgml::ast::{Block, BlockType, Document, InlineSpan};
    use pgml::lexer::SpanAttr;

    fn make_doc(blocks: Vec<Block>) -> Document {
        Document::new("Test".to_string()).with_blocks(blocks)
    }

    fn make_inline(text: &str) -> Vec<InlineSpan> {
        vec![InlineSpan::new(text.to_string())]
    }

    /// 테스트 헬퍼 — 운영과 동일한 단일 진입점(`render_with_raw_lines`)을 사용한다 (S5-2).
    ///
    /// 프로그램적 AST는 `start_line = 0`이므로 렌더러가 블록을 순차 배치한다.
    /// raw_lines 길이만 블록 점유 라인 수의 합으로 채워 주면 모든 블록이 렌더된다.
    fn render_ui(doc: &Document) -> Vec<ProcessedLine> {
        let total: usize = doc.blocks.iter().map(block_raw_line_count).sum();
        let raw = vec![String::new(); total.max(1)];
        UIRenderer.render_with_raw_lines(doc, &raw)
    }

    #[test]
    fn test_render_heading() {
        let doc = make_doc(vec![
            Block::new(BlockType::Heading {
                level: 1,
                inline: make_inline("Title"),
            }),
            Block::new(BlockType::Heading {
                level: 3,
                inline: make_inline("Subtitle"),
            }),
        ]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].header_level, 1);
        assert_eq!(lines[0].clean_text, "Title");
        assert_eq!(lines[1].header_level, 3);
    }

    #[test]
    fn test_render_paragraph() {
        let doc = make_doc(vec![Block::new(BlockType::Paragraph {
            inline: make_inline("Hello, PGML!"),
        })]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 1);
        assert!(!lines[0].is_special);
        assert_eq!(lines[0].clean_text, "Hello, PGML!");
    }

    #[test]
    fn test_render_multiline_paragraph() {
        let inline = vec![
            InlineSpan::new("첫 번째 줄").with_span(pgml::ast::SourceSpan {
                start_line: 1,
                start_col: 0,
                end_line: 1,
                end_col: 0,
            }),
            InlineSpan::new(" ").with_span(pgml::ast::SourceSpan {
                start_line: 1,
                start_col: 0,
                end_line: 1,
                end_col: 0,
            }),
            InlineSpan::new("두 번째 줄").with_span(pgml::ast::SourceSpan {
                start_line: 2,
                start_col: 0,
                end_line: 2,
                end_col: 0,
            }),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 2, "두 줄로 분할되어야 함");
        assert_eq!(lines[0].clean_text, "첫 번째 줄");
        assert_eq!(lines[1].clean_text, "두 번째 줄");
    }

    #[test]
    fn test_render_code_block() {
        let doc = make_doc(vec![Block::new(BlockType::CodeBlock {
            language: Some("rust".to_string()),
            code: "fn main() {}".to_string(),
        })]);
        let lines = render_ui(&doc);
        // Why: 코드 블록은 여는 줄 + 본문 줄 + 닫는 줄을 점유한다 (ADR-S6F §3.4, F11).
        assert_eq!(lines.len(), 3, "여는 줄 1 + 본문 1 + 닫는 줄 1");
        assert!(lines[0].is_code_start);
        assert!(lines[0].code_content.contains("fn main()"));
        assert!(lines[1].is_code_content, "본문 줄은 is_code_content");
        assert!(lines[2].is_code_content, "닫는 줄도 블록 소속");
    }

    #[test]
    fn test_render_horizontal_rule() {
        let doc = make_doc(vec![Block::new(BlockType::HorizontalRule)]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].is_hr);
    }

    #[test]
    fn test_render_unordered_list() {
        let items = vec![
            pgml::ast::ListItem::new(vec![Block::new(BlockType::Paragraph {
                inline: make_inline("Item 1"),
            })]),
            pgml::ast::ListItem::new(vec![Block::new(BlockType::Paragraph {
                inline: make_inline("Item 2"),
            })]),
        ];
        let doc = make_doc(vec![Block::new(BlockType::List {
            ordered: false,
            items,
        })]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].is_unordered_list);
        assert!(!lines[0].is_ordered_list);
        assert_eq!(lines[0].clean_text, "Item 1");
        // spans가 비어 있지 않은지 검증 (회귀 방지)
        assert!(
            !lines[0].spans.is_empty(),
            "List item spans must not be empty"
        );
        assert_eq!(lines[0].spans[0].text, "Item 1");
        assert!(!lines[0].spans[0].flags.contains(FormatFlags::BOLD));
    }

    #[test]
    fn test_render_ordered_list() {
        let items = vec![pgml::ast::ListItem::new(vec![Block::new(
            BlockType::Paragraph {
                inline: make_inline("First"),
            },
        )])];
        let doc = make_doc(vec![Block::new(BlockType::List {
            ordered: true,
            items,
        })]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].is_ordered_list);
        assert_eq!(lines[0].ordered_list_index, 1);
        // spans가 비어 있지 않은지 검증 (회귀 방지)
        assert!(
            !lines[0].spans.is_empty(),
            "List item spans must not be empty"
        );
        assert_eq!(lines[0].spans[0].text, "First");
    }

    #[test]
    fn test_render_list_with_inline_formatting() {
        // 굵게(Bold) 서식이 포함된 리스트 항목
        let inline = vec![
            InlineSpan::new("Bold ").with_attrs(vec![SpanAttr::Bold]),
            InlineSpan::new("and Normal"),
        ];
        let items = vec![pgml::ast::ListItem::new(vec![Block::new(
            BlockType::Paragraph { inline },
        )])];
        let doc = make_doc(vec![Block::new(BlockType::List {
            ordered: false,
            items,
        })]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].is_unordered_list);
        assert_eq!(lines[0].spans.len(), 2, "Inline spans must be preserved");
        assert!(
            lines[0].spans[0].flags.contains(FormatFlags::BOLD),
            "First span should be bold"
        );
        assert!(
            !lines[0].spans[1].flags.contains(FormatFlags::BOLD),
            "Second span should not be bold"
        );
        assert_eq!(lines[0].clean_text, "Bold and Normal");
    }

    #[test]
    fn test_render_blockquote() {
        let doc = make_doc(vec![Block::new(BlockType::BlockQuote {
            children: vec![Block::new(BlockType::Paragraph {
                inline: make_inline("인용문입니다."),
            })],
        })]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].is_blockquote);
    }

    #[test]
    fn test_render_table() {
        let rows = vec![pgml::ast::TableRow::new(vec![
            pgml::ast::TableCell::new(make_inline("A1")),
            pgml::ast::TableCell::new(make_inline("B1")),
        ])];
        let doc = make_doc(vec![Block::new(BlockType::Table {
            name: Some("TestTable".to_string()),
            rows,
        })]);
        let lines = render_ui(&doc);
        assert!(lines.len() >= 3);
        assert!(lines[0].is_table_start);
        assert_eq!(lines[0].table_title, "TestTable");
        assert!(lines[1].is_table_content);
    }

    #[test]
    fn test_render_inline_spans() {
        let inline = vec![
            InlineSpan::new("Bold ").with_attrs(vec![SpanAttr::Bold]),
            InlineSpan::new("Italic ").with_attrs(vec![SpanAttr::Italic]),
            InlineSpan::new("Normal"),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let lines = render_ui(&doc);
        assert_eq!(lines[0].spans.len(), 3);
        assert!(lines[0].spans[0].flags.contains(FormatFlags::BOLD));
        assert!(!lines[0].spans[0].flags.contains(FormatFlags::ITALIC));
        assert!(lines[0].spans[1].flags.contains(FormatFlags::ITALIC));
        assert!(!lines[0].spans[1].flags.contains(FormatFlags::BOLD));
        assert!(!lines[0].spans[2].flags.contains(FormatFlags::BOLD));
        assert!(!lines[0].spans[2].flags.contains(FormatFlags::ITALIC));
    }

    #[test]
    fn test_color_conversion() {
        let inline = vec![
            InlineSpan::new("Red text")
                .with_attrs(vec![SpanAttr::Color(ColorVal::Named("red".to_string()))]),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let lines = render_ui(&doc);
        assert!(lines[0].spans[0].has_color);
        assert_eq!(lines[0].spans[0].color, "red");
    }

    #[test]
    fn test_highlight_and_footnote_propagated() {
        // Why: Sprint 5 이전에는 Highlight/FootnoteRef 가 변환에서 폐기되어 UI 미표시였다 (S5-3).
        let inline = vec![
            InlineSpan::new("주의").with_attrs(vec![SpanAttr::Highlight]),
            InlineSpan::new("본문").with_attrs(vec![SpanAttr::FootnoteRef(2)]),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph { inline })]);
        let lines = render_ui(&doc);
        assert!(
            lines[0].spans[0].flags.contains(FormatFlags::HIGHLIGHT),
            "Highlight 가 SpanData 비트로 전달되어야 함"
        );
        assert_eq!(lines[0].spans[0].footnote, None);
        assert_eq!(
            lines[0].spans[1].footnote,
            Some(2),
            "FootnoteRef 번호가 전달되어야 함"
        );
        assert!(!lines[0].spans[1].flags.contains(FormatFlags::HIGHLIGHT));
        // 원문 무변형 (ADR-004 G7)
        assert_eq!(lines[0].spans[0].text, "주의");
        assert_eq!(lines[0].spans[1].text, "본문");
    }

    #[test]
    fn test_footnote_rendered_as_special_line() {
        let doc = make_doc(vec![Block::new(BlockType::Footnote {
            label: Some("note1".to_string()),
            children: vec![Block::new(BlockType::Paragraph {
                inline: make_inline("각주 내용"),
            })],
        })]);
        let lines = render_ui(&doc);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].is_special);
        assert!(lines[0].clean_text.contains("각주 내용"));
    }

    #[test]
    fn test_render_with_raw_lines_parity() {
        // render_with_raw_lines는 raw_lines와 같은 길이의 Vec을 반환해야 함
        let doc = make_doc(vec![
            Block::new(BlockType::Heading {
                level: 1,
                inline: make_inline("Title"),
            }),
            Block::new(BlockType::Paragraph {
                inline: make_inline("Hello"),
            }),
        ]);
        let raw = vec!["[H1] Title".to_string(), "Hello".to_string()];
        let result = UIRenderer.render_with_raw_lines(&doc, &raw);
        assert_eq!(result.len(), raw.len(), "길이가 일치해야 함");
    }

    #[test]
    fn test_render_with_raw_lines_extra_raw() {
        // raw_lines가 블록보다 많으면 남은 라인은 기본 ProcessedLine으로 채워짐
        let doc = make_doc(vec![Block::new(BlockType::Heading {
            level: 1,
            inline: make_inline("Title"),
        })]);
        let raw = vec!["[H1] Title".to_string(), "extra line".to_string()];
        let result = UIRenderer.render_with_raw_lines(&doc, &raw);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].header_level, 1);
        assert_eq!(result[1].header_level, 0); // extra line은 기본값
    }

    #[test]
    fn test_render_with_raw_lines_skips_stale_block_keeps_later() {
        // Why: 앞 블록의 라인 수 계산이 과대해 다음 블록 start_line이 '과거'가 되어도
        //      이후 블록은 여전히 렌더링되어야 한다 (WS3-b 전진 건너뛰기 방어).
        let rows: Vec<pgml::ast::TableRow> = (0..5)
            .map(|i| {
                pgml::ast::TableRow::new(vec![pgml::ast::TableCell::new(make_inline(&format!(
                    "r{}",
                    i
                )))])
            })
            .collect();
        // 표: count = 2 + 5 = 7 → 1~7 라인 점유
        let block0 =
            Block::new(BlockType::Table { name: None, rows }).with_span(pgml::ast::SourceSpan {
                start_line: 1,
                start_col: 0,
                end_line: 1,
                end_col: 0,
            });
        // stale: 표가 이미 지나간 라인(2)을 가리킴
        let block1 = Block::new(BlockType::Heading {
            level: 2,
            inline: make_inline("Stale"),
        })
        .with_span(pgml::ast::SourceSpan {
            start_line: 2,
            start_col: 0,
            end_line: 2,
            end_col: 0,
        });
        // 정상: 표 이후 라인(8)에서 렌더링되어야 함
        let block2 = Block::new(BlockType::Heading {
            level: 3,
            inline: make_inline("Last"),
        })
        .with_span(pgml::ast::SourceSpan {
            start_line: 8,
            start_col: 0,
            end_line: 8,
            end_col: 0,
        });
        let doc = make_doc(vec![block0, block1, block2]);

        let raw: Vec<String> = (0..10).map(|i| format!("line{}", i)).collect();
        let result = UIRenderer.render_with_raw_lines(&doc, &raw);

        assert!(
            result
                .iter()
                .any(|l| l.header_level == 3 && l.clean_text.contains("Last")),
            "stale 블록을 건너뛴 뒤 이후 블록이 렌더링되어야 함"
        );
    }

    #[test]
    fn test_block_raw_line_count_table() {
        let rows = vec![
            pgml::ast::TableRow::new(vec![pgml::ast::TableCell::new(make_inline("A"))]),
            pgml::ast::TableRow::new(vec![pgml::ast::TableCell::new(make_inline("B"))]),
        ];
        let block = Block::new(BlockType::Table { name: None, rows });
        assert_eq!(block_raw_line_count(&block), 4); // 2 + 2 rows
    }

    /// 파싱 실패 폴백 — 모든 라인의 원문이 span 으로 남아 화면에서 사라지지 않는다.
    #[test]
    fn raw_fallback_keeps_every_line_visible() {
        let raw = vec![
            "[H1]제목".to_string(),
            "[B]짝 없는 여는 태그".to_string(),
            "".to_string(),
            "[/TL]".to_string(),
        ];
        let lines = UIRenderer.render_raw_fallback(&raw);
        assert_eq!(lines.len(), raw.len(), "라인 수가 보존되어야 한다");
        for (i, line) in lines.iter().enumerate() {
            assert_eq!(line.clean_text, raw[i], "{i}번 라인 원문이 보존되어야 한다");
        }
        // 빈 줄 외에는 span 이 있어야 Slint 가 아무것도 그리지 않는 상태(백지)를 피한다.
        assert_eq!(lines[0].spans.len(), 1);
        assert_eq!(lines[1].spans[0].text, raw[1]);
        assert!(lines[2].spans.is_empty(), "빈 줄은 span 을 만들지 않는다");
    }

    /// 주석 라인은 AST 블록이 아니어도 `is_comment` 로 표시되어 렌더 분기가 살아난다 (MV-RD-06).
    #[test]
    fn comment_lines_are_marked_for_rendering() {
        let raw = vec![
            "본문".to_string(),
            "// 설명 주석".to_string(),
            "   // 들여쓴 주석".to_string(),
        ];
        let doc = make_doc(vec![Block::new(BlockType::Paragraph {
            inline: make_inline("본문"),
        })]);
        let lines = UIRenderer.render_with_raw_lines(&doc, &raw);
        assert!(!lines[0].is_comment);
        assert!(
            lines[1].is_comment,
            "주석 라인은 is_comment 여야 화면에 보인다"
        );
        assert!(lines[2].is_comment, "선행 공백이 있는 주석도 인식한다");
        assert_eq!(lines[1].clean_text, "// 설명 주석");
    }
}
