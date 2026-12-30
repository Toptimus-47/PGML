//! 블록 서식 진입점용 **순수 변환** — 제목·목록·인용·코드 토글 (WS7-22 / UX3).
//!
//! # Why 순수 함수인가
//!
//! 블록 태그는 **라인 시작(선행 공백 허용)에서만** 유효하다(ADR-004 G1). 들여쓰기 접두를
//! 보존한 채 태그만 삽입/제거하려면 문자열 규칙이 한 곳에 모여야 하고, GUI 없이 회귀를
//! 고정할 수 있어야 한다(`indent_ops`·`wrap` 과 같은 계약).
//!
//! # 계약
//!
//! - 모든 함수는 `None` 을 돌려줄 수 있다 = **변경 없음**(빈 라인 등). 호출자는 무동작 처리.
//! - 원문을 변조하지 않는다: 태그·표식만 더하거나 뺀다. 공백 정규화·트림은 하지 않는다.
//! - 코드 블록은 **줄 수가 변한다** — `[CD]`/`[/CD]` 를 각각 한 줄로 삽입/제거한다.

/// 선행 화이트스페이스(공백·탭)와 나머지를 분리한다.
fn split_indent(line: &str) -> (&str, &str) {
    let rest = line.trim_start_matches([' ', '\t']);
    let idx = line.len() - rest.len();
    (&line[..idx], rest)
}

/// 라인 시작의 헤딩 태그(`[H1]`~`[H6]`)를 인식한다 — `(레벨, 태그 바이트 길이)`.
fn heading_tag_at(rest: &str) -> Option<(u8, usize)> {
    if !rest.starts_with('[') {
        return None;
    }
    let upper = rest.to_ascii_uppercase();
    let bytes = upper.as_bytes();
    if bytes.len() < 4 || bytes[0] != b'[' || bytes[1] != b'H' || bytes[3] != b']' {
        return None;
    }
    let level = match bytes[2] {
        b'1'..=b'6' => bytes[2] - b'0',
        _ => return None,
    };
    Some((level, 4))
}

/// 제목 토글 — 없으면 `[H1]`, 있으면 `H1 → H2 → H3 → 해제`.
///
/// Why 한 버튼 사이클인가: 툴바 폭 제약에서 H1~H6 버튼 6개는 과하고, `H4`~`H6` 은
///      원문 편집으로 도달 가능하다. 자주 쓰는 3단계만 순환시킨다.
pub fn cycle_heading(line: &str) -> Option<String> {
    let (indent, rest) = split_indent(line);
    if rest.trim().is_empty() {
        return None;
    }
    let Some((level, tag_len)) = heading_tag_at(rest) else {
        return Some(format!("{indent}[H1]{rest}"));
    };
    let tail = &rest[tag_len..];
    match level {
        1 => Some(format!("{indent}[H2]{tail}")),
        2 => Some(format!("{indent}[H3]{tail}")),
        3 => Some(format!("{indent}{tail}")),
        _ => Some(format!("{indent}[H1]{tail}")),
    }
}

/// 목록 표식 토글 — 순서 없음 `- `, 있으면 표식 제거(순서 있는 `#. `/`# ` 도 제거).
pub fn toggle_list_marker(line: &str) -> Option<String> {
    let (indent, rest) = split_indent(line);
    if rest.trim().is_empty() {
        return None;
    }
    for marker in ["- ", "* ", "#. ", "# "] {
        if let Some(after) = rest.strip_prefix(marker) {
            return Some(format!("{indent}{after}"));
        }
    }
    Some(format!("{indent}- {rest}"))
}

/// 인용 표식 토글 — `> ` 를 붙이거나 뗀다.
pub fn toggle_quote_marker(line: &str) -> Option<String> {
    let (indent, rest) = split_indent(line);
    if rest.trim().is_empty() {
        return None;
    }
    if let Some(after) = rest.strip_prefix("> ") {
        return Some(format!("{indent}{after}"));
    }
    if rest == ">" {
        return Some(indent.to_string());
    }
    Some(format!("{indent}> {rest}"))
}

/// 코드 블록 토글 결과 — 줄 수가 변하므로 전체 라인 벡터를 돌려준다.
pub struct CodeBlockEdit {
    pub lines: Vec<String>,
    /// 편집 후 캐럿이 놓일 라인(문서 본문 라인 인덱스).
    pub caret_line: usize,
}

/// 현재 라인을 `[CD]`/`[/CD]` 로 감싸거나, 이미 감싸져 있으면 두 태그 줄을 제거한다.
///
/// Why 위로 스캔하는가: "지금 내가 코드 블록 안인가"는 앞선 여는/닫는 태그 순서로만
///      판정된다(내부는 리터럴이라 다른 신호가 없다 — ADR-004 G9).
pub fn toggle_code_block(lines: &[String], idx: usize) -> Option<CodeBlockEdit> {
    if idx >= lines.len() {
        return None;
    }

    let mut open_at: Option<usize> = None;
    for (i, line) in lines.iter().enumerate().take(idx + 1) {
        let (_, rest) = split_indent(line);
        let upper = rest.to_ascii_uppercase();
        if upper.starts_with("[/CD]") {
            open_at = None;
        } else if upper.starts_with("[CD]") || upper.starts_with("[CD ") {
            open_at = Some(i);
        }
    }

    if let Some(open) = open_at {
        let close = lines
            .iter()
            .enumerate()
            .skip(open + 1)
            .find(|(_, line)| {
                let (_, rest) = split_indent(line);
                rest.to_ascii_uppercase().starts_with("[/CD]")
            })
            .map(|(i, _)| i);

        let mut out = lines.to_vec();
        match close {
            Some(c) => {
                out.remove(c);
                out.remove(open);
            }
            // 닫히지 않은 블록 — 여는 태그만 제거해 파싱 오류 상태에서 빠져나온다.
            None => {
                out.remove(open);
            }
        }
        let caret_line = idx.min(out.len().saturating_sub(1));
        return Some(CodeBlockEdit {
            lines: out,
            caret_line,
        });
    }

    let mut out = lines.to_vec();
    out.insert(idx, "[CD]".to_string());
    out.insert(idx + 2, "[/CD]".to_string());
    Some(CodeBlockEdit {
        lines: out,
        caret_line: idx + 1,
    })
}

#[cfg(test)]
mod tests {
    use super::{cycle_heading, toggle_code_block, toggle_list_marker, toggle_quote_marker};

    fn lines(src: &[&str]) -> Vec<String> {
        src.iter().map(|s| s.to_string()).collect()
    }

    /// 제목은 H1 → H2 → H3 → 해제로 순환하며 들여쓰기를 보존한다.
    #[test]
    fn heading_cycles_and_keeps_indent() {
        assert_eq!(cycle_heading("제목").as_deref(), Some("[H1]제목"));
        assert_eq!(cycle_heading("[H1]제목").as_deref(), Some("[H2]제목"));
        assert_eq!(cycle_heading("[H2]제목").as_deref(), Some("[H3]제목"));
        assert_eq!(cycle_heading("[H3]제목").as_deref(), Some("제목"));
        // 범위 밖 레벨(H4~H6)은 H1 로 복귀한다.
        assert_eq!(cycle_heading("[H5]제목").as_deref(), Some("[H1]제목"));
        // 들여쓴 라인은 접두를 보존한다(ADR-004 G1: 선행 공백 허용).
        assert_eq!(cycle_heading("\t  본문").as_deref(), Some("\t  [H1]본문"));
    }

    /// 빈 라인은 블록 서식을 만들지 않는다(변경 없음).
    #[test]
    fn blank_line_is_noop_for_block_ops() {
        assert_eq!(cycle_heading(""), None);
        assert_eq!(cycle_heading("   "), None);
        assert_eq!(toggle_list_marker(""), None);
        assert_eq!(toggle_quote_marker("\t "), None);
    }

    /// 목록 표식 토글 — 붙이고, 떼고, 순서 목록 표식도 제거한다.
    #[test]
    fn list_marker_toggles() {
        assert_eq!(toggle_list_marker("항목").as_deref(), Some("- 항목"));
        assert_eq!(toggle_list_marker("- 항목").as_deref(), Some("항목"));
        assert_eq!(toggle_list_marker("* 항목").as_deref(), Some("항목"));
        assert_eq!(toggle_list_marker("#. 항목").as_deref(), Some("항목"));
        assert_eq!(toggle_list_marker("  항목").as_deref(), Some("  - 항목"));
    }

    /// 인용 표식 토글.
    #[test]
    fn quote_marker_toggles() {
        assert_eq!(toggle_quote_marker("문장").as_deref(), Some("> 문장"));
        assert_eq!(toggle_quote_marker("> 문장").as_deref(), Some("문장"));
        assert_eq!(toggle_quote_marker("\t> 문장").as_deref(), Some("\t문장"));
        assert_eq!(toggle_quote_marker(">").as_deref(), Some(""));
    }

    /// 코드 블록은 두 태그 줄을 삽입하고, 같은 위치에서 다시 누르면 제거한다.
    #[test]
    fn code_block_wraps_and_unwraps() {
        let src = lines(&["앞", "본문", "뒤"]);
        let wrapped = toggle_code_block(&src, 1).expect("변경 있음");
        assert_eq!(wrapped.lines, lines(&["앞", "[CD]", "본문", "[/CD]", "뒤"]));
        assert_eq!(
            wrapped.caret_line, 2,
            "캐럿은 원래 라인(코드 본문)에 남는다"
        );

        let unwrapped = toggle_code_block(&wrapped.lines, 2).expect("변경 있음");
        assert_eq!(unwrapped.lines, lines(&["앞", "본문", "뒤"]));
    }

    /// 닫히지 않은 코드 블록은 여는 태그만 제거해 오류 상태에서 빠져나온다.
    #[test]
    fn unclosed_code_block_is_recovered_by_removing_open_tag() {
        let src = lines(&["[CD]", "본문"]);
        let out = toggle_code_block(&src, 1).expect("변경 있음");
        assert_eq!(out.lines, lines(&["본문"]));
    }
}
