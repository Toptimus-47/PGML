//! 포맷 정규화 계층 — Sprint 7 `S7-3a` / ADR-S7 §2.4 (`D-S7-4=A`).
//!
//! # 역할(계약)
//!
//! **원문 라인을 표기 보존한 채 정규화**한다. AST 를 거치지 않으므로 표 별칭·셀 구분자 원표기·
//! 목록 표식 같은 표기 정보가 손실되지 않는다([`crate::serialize`] 와 역할이 반대다).
//!
//! # 허용 규칙(전부)
//!
//! 1. 개행 정규화 `CRLF`/`CR` → `LF` — [`normalize_newlines()`]
//! 2. 각 라인 후행 공백·탭 제거 — [`normalize_lines()`]
//! 3. 연속 빈 줄을 최대 1줄로 축약
//! 4. 파일 선두 빈 줄 제거
//!
//! # 예외 구간(정규화 제외)
//!
//! | 구간 | 제외 이유 |
//! |---|---|
//! | `[CD]` ~ `[/CD]` | 코드의 후행 공백은 의미를 가진다(§1.3 · `G9`) |
//! | `[TL]`/`[TB]`/`[TBL]` ~ 대응 닫는 태그 | 셀 개수가 구분자 개수로 결정되므로(§1.6.2 · `G3`) 후행 탭 트리밍은 **마지막 빈 셀 소실**을 유발한다 |
//!
//! 예외 구간은 **여는 태그 라인과 닫는 태그 라인을 포함**한다.
//! Why: 파서는 태그 뒤 잔여 공백을 코드 본문/표 셀 내용으로 흡수한다 —
//!      태그 라인을 트리밍하면 구조가 바뀐다(실측: `[CD]   ` → `code` 가 `"   "` 로 시작).
//!
//! # 불변식
//!
//! - 구조 항등: `trailing_ws_insensitive_eq(parse(format(x)), parse(x))`
//! - 멱등: `format(format(x)) == format(x)`
//!
//! 구조 항등 비교에는 [`crate::serialize::structural_eq`] 가 아니라 [`trailing_ws_insensitive_eq()`] 를 쓴다.
//! Why: 규칙 2 는 인라인 텍스트의 후행 공백을 제거하는데, 파서는 그 공백을 `InlineSpan::text` 에
//!      그대로 담는다(실측: `"Hello   "` vs `"Hello"` 는 `structural_eq` 에서 불일치).
//!      즉 계약 §2.4 의 규칙 2 와 `structural_eq` 는 문자 그대로는 양립하지 않는다 —
//!      ADR-S7 §2.4 부록(2026-02)이 "후행 공백 무시 프로젝션"으로 비교하도록 확정했다.

use crate::ast::{Block, BlockType, Document, InlineSpan};

/// 모든 개행(CRLF/CR)을 LF로 정규화한다.
///
/// Why: 파일 열기 시 `split('\n')` 만 쓰면 Windows 개행의 `'\r'` 이 각 라인 끝에 잔존한다.
pub fn normalize_newlines(input: &str) -> String {
    input.replace("\r\n", "\n").replace('\r', "\n")
}

/// 정규화 예외 구간.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Region {
    /// 일반 구간 — 허용 규칙 4개가 모두 적용된다.
    Normal,
    /// `[CD]` ~ `[/CD]` — 원문 그대로 보존.
    Code,
    /// `[TL]`/`[TB]`/`[TBL]` ~ 닫는 태그 — 원문 그대로 보존.
    Table,
}

/// 원문 라인 목록을 포맷 정규화한다(순수 함수, 라인 단위).
///
/// 개행 정규화(규칙 1)는 이미 분리된 라인에는 적용할 수 없으므로 호출자가
/// [`normalize_newlines()`] 를 먼저 적용한 뒤 이 함수를 호출한다.
/// 파일 말미의 빈 줄(= 후행 개행의 표현)은 **추가·제거하지 않는다**(계약 §2.4 금지 규칙).
pub fn normalize_lines(raw: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(raw.len());
    // Why: 연속 빈 줄 축약을 "즉시 방출"이 아니라 "지연 방출"로 두면, 뒤따르는 예외 구간
    //      시작 태그 앞에서 1줄만 방출하는 규칙을 같은 변수로 처리할 수 있다.
    let mut pending_blank = false;
    let mut region = Region::Normal;

    for line in raw {
        // 블록 태그는 "라인 시작(선행 공백·탭 허용)"에서만 유효하다 (ADR-004 G1).
        let head = line.trim_start_matches([' ', '\t']);

        match region {
            Region::Code => {
                // Why: 닫는 태그 라인까지 원문 유지 — 태그 앞 텍스트는 코드 본문이다.
                out.push(line.clone());
                if contains_code_close(line) {
                    region = Region::Normal;
                }
                continue;
            }
            Region::Table => {
                out.push(line.clone());
                if is_table_close_tag(head) {
                    region = Region::Normal;
                }
                continue;
            }
            Region::Normal => {}
        }

        if is_code_open_tag(head) {
            flush_pending_blank(&mut out, &mut pending_blank);
            out.push(line.clone());
            region = Region::Code;
            continue;
        }
        if is_table_open_tag(head) {
            flush_pending_blank(&mut out, &mut pending_blank);
            out.push(line.clone());
            region = Region::Table;
            continue;
        }

        let trimmed = trim_trailing(line);
        if trimmed.is_empty() {
            // 규칙 4(선두 빈 줄 제거): 아직 아무것도 방출하지 않았으면 버린다.
            // 규칙 3(연속 빈 줄 축약): 방출은 뒤로 미루고 1줄만 기억한다.
            if !out.is_empty() {
                pending_blank = true;
            }
        } else {
            flush_pending_blank(&mut out, &mut pending_blank);
            out.push(trimmed.to_string());
        }
    }

    // Why: 파일 말미 빈 줄은 "후행 개행"의 표현이므로 지연분을 반드시 방출한다.
    flush_pending_blank(&mut out, &mut pending_blank);
    out
}

/// 후행 공백·탭(및 잔존 `\r`)을 제거한다.
///
/// Why: `\r` 은 [`normalize_newlines()`] 로 이미 제거되지만, 에디터 `raw_lines` 처럼
///      문자열을 거치지 않고 라인 벡터를 직접 받는 경로의 안전망으로 함께 제거한다.
fn trim_trailing(line: &str) -> &str {
    line.trim_end_matches([' ', '\t', '\r'])
}

fn flush_pending_blank(out: &mut Vec<String>, pending_blank: &mut bool) {
    if *pending_blank {
        out.push(String::new());
        *pending_blank = false;
    }
}

/// 라인 선두 태그의 내부 문자열(공백 제거·대문자화)을 반환한다.
///
/// Why: 렉서(`parse_tag` / `parse_table_tag_resilient`)와 같은 판정 기준을 쓰기 위해,
///      `[...]` 꺾쇠가 유실된 WYSIWYG 편집 중 상태도 라인 끝까지를 내부로 본다.
fn tag_inner(head: &str) -> Option<String> {
    let rest = head.strip_prefix('[')?;
    let end = rest.find(']').unwrap_or(rest.len());
    Some(rest[..end].trim().to_uppercase())
}

fn is_code_open_tag(head: &str) -> bool {
    match tag_inner(head) {
        Some(inner) => inner == "CD" || inner.starts_with("CD "),
        None => false,
    }
}

fn has_table_tag_prefix(inner: &str) -> bool {
    let Some(rest) = inner
        .strip_prefix("TBL")
        .or_else(|| inner.strip_prefix("TL"))
        .or_else(|| inner.strip_prefix("TB"))
    else {
        return false;
    };
    rest.is_empty() || rest.starts_with('(') || rest.starts_with(':') || rest.starts_with(';')
}

fn is_table_open_tag(head: &str) -> bool {
    match tag_inner(head) {
        Some(inner) => has_table_tag_prefix(&inner),
        None => false,
    }
}

fn is_table_close_tag(head: &str) -> bool {
    match tag_inner(head) {
        Some(inner) => inner == "/TL" || inner == "/TB" || inner == "/TBL",
        None => false,
    }
}

/// 코드 블록 닫는 태그 포함 여부.
///
/// Why: 렉서는 코드 블록 내부에서 `[/CD]` 를 행 어디에서든(대소문자 무시) 닫는 태그로 본다.
fn contains_code_close(line: &str) -> bool {
    line.to_uppercase().contains("[/CD]")
}

/// 포맷 전용 구조 비교 — 인라인 텍스트의 **후행 공백을 무시**하고 비교한다.
///
/// Why: 포맷 규칙 2 는 라인 후행 공백을 제거하고, 파서는 그 공백을 `InlineSpan::text` 에 담는다.
///      [`crate::serialize::structural_eq`] 를 그대로 쓰면 규칙 2 를 적용한 문서가 항상 불일치로
///      판정되어 불변식을 검증할 수 없다(ADR-S7 §2.4 부록 — A안).
///      `structural_eq` 본체는 손대지 않는다(직렬화 계약 §2.1 의 projection 은 불변).
pub fn trailing_ws_insensitive_eq(a: &Document, b: &Document) -> bool {
    let mut left = a.clone();
    let mut right = b.clone();
    rtrim_inline_trailing_ws(&mut left);
    rtrim_inline_trailing_ws(&mut right);
    crate::serialize::structural_eq(&left, &right)
}

fn rtrim_inline_trailing_ws(doc: &mut Document) {
    rtrim_blocks(&mut doc.blocks);
}

fn rtrim_blocks(blocks: &mut [Block]) {
    for block in blocks.iter_mut() {
        match &mut block.kind {
            BlockType::Heading { inline, .. } | BlockType::Paragraph { inline } => {
                rtrim_spans(inline);
            }
            BlockType::BlockQuote { children } | BlockType::Footnote { children, .. } => {
                rtrim_blocks(children);
            }
            BlockType::List { items, .. } => {
                for item in items.iter_mut() {
                    rtrim_blocks(&mut item.children);
                }
            }
            BlockType::Table { rows, .. } => {
                for row in rows.iter_mut() {
                    for cell in row.cells.iter_mut() {
                        rtrim_spans(&mut cell.inline);
                    }
                }
            }
            // Why: 코드 본문은 후행 공백이 의미를 가지므로 비교에서도 그대로 둔다(예외 구간 계약).
            BlockType::CodeBlock { .. } | BlockType::HorizontalRule => {}
        }
    }
}

fn rtrim_spans(spans: &mut [InlineSpan]) {
    for span in spans.iter_mut() {
        let trimmed = span.text.trim_end().to_string();
        span.text = trimmed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_pgml;

    fn lines(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn normalized(items: &[&str]) -> Vec<String> {
        normalize_lines(&lines(items))
    }

    #[test]
    fn s7_3a_normalize_newlines_crlf_and_cr() {
        assert_eq!(normalize_newlines("a\r\nb\rc"), "a\nb\nc");
        assert_eq!(normalize_newlines("plain\nunix"), "plain\nunix");
    }

    #[test]
    fn s7_3a_rule2_trims_trailing_space_and_tab() {
        assert_eq!(
            normalized(&["a  ", "b\t\t", "c \t"]),
            lines(&["a", "b", "c"])
        );
        // 선행 공백은 표기(들여쓰기)이므로 보존한다.
        assert_eq!(normalized(&["   a  "]), lines(&["   a"]));
    }

    #[test]
    fn s7_3a_rule3_collapses_blank_runs() {
        assert_eq!(
            normalized(&["a", "", "", "", "b"]),
            lines(&["a", "", "b"]),
            "연속 빈 줄은 최대 1줄"
        );
        // 공백만 있는 라인도 빈 줄로 취급해 축약한다.
        assert_eq!(normalized(&["a", "", "   ", "b"]), lines(&["a", "", "b"]));
    }

    #[test]
    fn s7_3a_rule4_removes_leading_blanks() {
        assert_eq!(normalized(&["", "  ", "a"]), lines(&["a"]));
        assert_eq!(normalized(&["", "", ""]), Vec::<String>::new());
    }

    #[test]
    fn s7_3a_trailing_newline_is_not_added_or_removed() {
        // "a\n" → ["a", ""] 는 후행 개행의 표현이므로 유지한다.
        assert_eq!(normalized(&["a", ""]), lines(&["a", ""]));
        // 후행 개행이 없으면 추가하지 않는다.
        assert_eq!(normalized(&["a"]), lines(&["a"]));
    }

    #[test]
    fn s7_3a_code_block_is_verbatim_including_edge_lines() {
        let input = lines(&["[CD]", "let x = 1;   ", "", "", "[/CD]  "]);
        assert_eq!(
            normalize_lines(&input),
            input,
            "코드 블록 내부·여는/닫는 태그 라인은 원문 유지"
        );
    }

    #[test]
    fn s7_3a_unclosed_code_block_keeps_rest_verbatim() {
        let input = lines(&["[CD]", "a   ", "", "", "b  "]);
        assert_eq!(normalize_lines(&input), input, "미닫힘 블록은 EOF까지 보존");
    }

    #[test]
    fn s7_3a_table_block_is_verbatim_including_last_empty_cell() {
        let input = lines(&["[TBL]", "A\tB\t", "", "C\tD", "[/TBL]  "]);
        assert_eq!(
            normalize_lines(&input),
            input,
            "표 블록은 말미 빈 셀·빈 줄까지 원문 유지"
        );
    }

    #[test]
    fn s7_3a_indented_block_tags_start_exception_region() {
        let input = lines(&["  [CD]", "a   ", "  [/CD]"]);
        assert_eq!(normalize_lines(&input), input, "선행 공백 허용(G1)");
    }

    #[test]
    fn s7_3a_inline_tags_do_not_open_regions() {
        // 태그가 라인 시작이 아니면 리터럴 텍스트다 (ADR-004 G1).
        let input = lines(&["text [CD] inline   ", "text [TL] inline   "]);
        assert_eq!(
            normalize_lines(&input),
            lines(&["text [CD] inline", "text [TL] inline"])
        );
    }

    #[test]
    fn s7_3a_line_start_table_tag_opens_region_even_with_trailing_text() {
        // Why: 렉서는 라인 시작 `[TL] 뒤 텍스트` 도 표 열림으로 본다(뒤 텍스트는 셀 내용).
        //      포맷터가 다른 판정을 쓰면 그 라인의 후행 공백을 지워 셀 내용을 바꾼다.
        let input = lines(&["[TL] inline   ", "a\tb", "[/TL]"]);
        assert_eq!(normalize_lines(&input), input);
    }

    #[test]
    fn s7_3a_marker_notation_is_preserved() {
        let input = lines(&["* 항목", "# 관용", "[HZ]", "[TL]", "a\tb", "[/TL]"]);
        assert_eq!(
            normalize_lines(&input),
            input,
            "표기 변환 금지(§2.4 금지 규칙)"
        );
    }

    #[test]
    fn s7_3a_is_idempotent() {
        let input = lines(&[
            "",
            "[H1] 제목   ",
            "",
            "",
            "본문  ",
            "[CD]",
            "  code   ",
            "",
            "[/CD]",
            "[TBL]",
            "a\tb\t",
            "[/TBL]",
        ]);
        let once = normalize_lines(&input);
        assert_eq!(
            normalize_lines(&once),
            once,
            "format(format(x)) == format(x)"
        );
    }

    #[test]
    fn s7_3a_structure_is_preserved_for_plain_text() {
        let source = "  [H1] 제목  \n\n\n  본문   \n\n\n";
        let doc = parse_pgml(source).expect("parse");
        let raw: Vec<String> = source.split('\n').map(|s| s.to_string()).collect();
        let formatted = normalize_lines(&raw).join("\n");
        let doc2 = parse_pgml(&formatted).expect("parse formatted");
        assert!(
            trailing_ws_insensitive_eq(&doc, &doc2),
            "구조 항등 실패\n--- raw ---\n{:?}\n--- formatted ---\n{:?}",
            source,
            formatted
        );
    }

    #[test]
    fn s7_3a_table_last_empty_cell_survives_format() {
        let source = "[TBL]\nA\tB\t\n[/TBL]\n";
        let raw: Vec<String> = source.split('\n').map(|s| s.to_string()).collect();
        let formatted = normalize_lines(&raw).join("\n");
        let doc = parse_pgml(&formatted).expect("parse");
        let cells = match &doc.blocks[0].kind {
            BlockType::Table { rows, .. } => rows[0].cells.len(),
            other => panic!("표가 아님: {:?}", other),
        };
        assert_eq!(cells, 3, "말미 빈 셀이 포맷 후에도 보존되어야 한다");
    }

    #[test]
    fn s7_3a_structural_eq_alone_would_fail() {
        // Why: A안(후행 공백 무시 프로젝션)이 왜 필요한지 고정한다.
        //      규칙 2 를 적용하면 인라인 텍스트가 달라져 structural_eq 는 불일치다.
        let a = parse_pgml("Hello   \nworld\n").expect("parse");
        let b = parse_pgml("Hello\nworld\n").expect("parse");
        assert!(!crate::serialize::structural_eq(&a, &b), "전제 확인");
        assert!(
            trailing_ws_insensitive_eq(&a, &b),
            "프로젝션은 동등으로 판정"
        );
    }
}
