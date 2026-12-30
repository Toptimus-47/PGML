//! 들여쓰기 편집 순수 헬퍼 (ADR-S6F §3.3, 명세 `docs/LANGUAGE_SPEC.md` §1.5.7).
//!
//! # 왜 별도 모듈인가
//!
//! [`EditorHandlers`](crate::handlers::EditorHandlers) 는 Slint 컴포넌트 참조·undo 히스토리와 얽혀 있어
//! 단위 테스트가 어렵다. 중첩 편집 규칙(승계·탈출·outdent·병합·탐색)을 **문자열 순수 함수**로 분리하면
//! 키보드 없이 규칙 자체를 고정할 수 있다. 핸들러는 이 결과를 상태에 반영만 한다.

/// 선행 화이트스페이스(공백·탭)의 **바이트** 길이.
pub fn leading_ws_len(line: &str) -> usize {
    line.len() - line.trim_start_matches([' ', '\t']).len()
}

/// 선행 화이트스페이스 슬라이스.
pub fn leading_ws(line: &str) -> &str {
    &line[..leading_ws_len(line)]
}

/// 선행 ws 이후에 등장하는 목록 마커를 반환한다(`- ` · `* ` · `#. ` · `# `).
///
/// Why: 정본은 `#. ` 이지만 `# ` 도 관용 표기로 인정한다(ADR-004 G13, 명세 §1.5).
pub fn list_marker(line: &str) -> Option<&'static str> {
    let rest = &line[leading_ws_len(line)..];
    ["#. ", "- ", "* ", "# "]
        .into_iter()
        .find(|m| rest.starts_with(m))
}

/// 목록 항목의 본문(마커 이후)이 비어 있는지.
pub fn is_empty_list_item(line: &str) -> bool {
    match list_marker(line) {
        Some(m) => line[leading_ws_len(line) + m.len()..].trim().is_empty(),
        None => false,
    }
}

/// 줄이 선행 화이트스페이스만으로 구성되어 있는지(빈 문자열은 false).
pub fn is_ws_only(line: &str) -> bool {
    !line.is_empty() && line.trim_start_matches([' ', '\t']).is_empty()
}

/// 깊이를 **1단계 감소**시킨다(`\t` 1개 또는 공백 4개 제거).
///
/// 반환값은 (새 줄, 캐럿 델타). 감소할 들여쓰기가 없으면 `None`(깊이 0 무동작).
pub fn outdent(line: &str) -> Option<(String, i32)> {
    let ws = leading_ws(line);
    let rest = &line[ws.len()..];
    if let Some(tail) = ws.strip_prefix('\t') {
        return Some((format!("{}{}", tail, rest), -1));
    }
    if let Some(tail) = ws.strip_prefix("    ") {
        return Some((format!("{}{}", tail, rest), -4));
    }
    None
}

/// Tab 입력 결과. 캐럿이 본문 안이면 `None`(깊이 무변경, 명세 §1.5.7).
pub fn insert_tab(line: &str, cursor: usize) -> Option<(String, usize)> {
    let ws_len = leading_ws_len(line);
    if cursor > ws_len || !line.is_char_boundary(cursor) {
        return None;
    }
    let (left, right) = line.split_at(cursor);
    Some((format!("{}\t{}", left, right), cursor + 1))
}

/// Enter(줄 분할) 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitResult {
    /// 새 줄을 만든다. `next_caret` 은 새 줄에서 캐럿이 놓일 바이트 위치(승계 접두부 끝).
    Split {
        current: String,
        next: String,
        next_caret: usize,
    },
    /// 빈 목록 항목에서 Enter — 새 줄 없이 **목록 탈출**(마커 제거 + 깊이 1단계 감소).
    ExitList { current: String },
}

/// Enter 로 줄을 나눈다(명세 §1.5.7).
///
/// 1. 분할 지점 앞 **선행 화이트스페이스를 새 줄 접두부로 승계**한다.
/// 2. 분할한 줄이 목록 항목이면 **마커도 승계**한다.
/// 3. 마커 뒤에 내용이 없는 상태에서 Enter 면 **마커를 제거하고 깊이를 1단계 줄인다**(목록 탈출 경로).
pub fn split_line(line: &str, cursor: usize) -> SplitResult {
    let mut cursor = cursor.min(line.len());
    while cursor > 0 && !line.is_char_boundary(cursor) {
        cursor -= 1;
    }

    // 목록 탈출: 마커만 있는 항목에서 Enter
    if is_empty_list_item(line) {
        let ws = leading_ws(line);
        let reduced = ws
            .strip_prefix('\t')
            .or_else(|| ws.strip_prefix("    "))
            .unwrap_or(ws);
        return SplitResult::ExitList {
            current: reduced.to_string(),
        };
    }

    let marker_end = leading_ws_len(line) + list_marker(line).map_or(0, |m| m.len());
    // 캐럿이 마커 뒤에 있을 때만 마커를 승계한다(마커 내부/앞에서 Enter 하면 마커를 복제하지 않는다).
    let prefix_len = if marker_end > leading_ws_len(line) && cursor >= marker_end {
        marker_end
    } else {
        leading_ws_len(line)
    };
    let prefix = &line[..prefix_len];

    let (first, second) = line.split_at(cursor);
    let next = format!("{}{}", prefix, second);
    SplitResult::Split {
        current: first.to_string(),
        next,
        next_caret: prefix_len,
    }
}

/// Backspace 병합: 병합되는 줄의 선행 화이트스페이스를 제거하고 이어 붙인다(명세 §1.5.7).
pub fn merge_lines(prev: &str, cur: &str) -> String {
    format!("{}{}", prev, cur.trim_start_matches([' ', '\t']))
}

/// ↑/↓ 탐색에서 이 줄을 건너뛸지 판정한다(ADR-S6F `D5=A`).
///
/// Why: 목록·인용 줄은 `is_special` 이지만 편집 대상이므로 건너뛰면 키보드로 도달할 수 없다.
///      표·코드 블록은 종전대로 건너뛴다(전용 편집 경로가 있다).
pub fn navigation_skips(
    is_table_content: bool,
    is_table_start: bool,
    is_special: bool,
    is_list_or_quote: bool,
    table_source_mode: bool,
) -> bool {
    if table_source_mode || is_table_start {
        return false;
    }
    is_table_content || (is_special && !is_list_or_quote)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leading_ws_counts_tabs_and_spaces() {
        assert_eq!(leading_ws_len("\t\t- x"), 2);
        assert_eq!(leading_ws_len("    text"), 4);
        assert_eq!(leading_ws_len("text"), 0);
        assert_eq!(leading_ws("\t- x"), "\t");
    }

    #[test]
    fn list_marker_is_detected_after_indent() {
        assert_eq!(list_marker("- a"), Some("- "));
        assert_eq!(list_marker("\t#. b"), Some("#. "));
        assert_eq!(list_marker("  * c"), Some("* "));
        assert_eq!(list_marker("# d"), Some("# "));
        assert_eq!(list_marker("plain"), None);
    }

    #[test]
    fn split_carries_leading_whitespace() {
        let r = split_line("\t\t항목 본문", "\t\t".len() + "항목".len());
        match r {
            SplitResult::Split {
                current,
                next,
                next_caret,
            } => {
                assert_eq!(current, "\t\t항목");
                assert_eq!(next, "\t\t 본문");
                assert_eq!(next_caret, 2);
            }
            other => panic!("Split 이어야 한다: {other:?}"),
        }
    }

    #[test]
    fn split_carries_list_marker() {
        let line = "\t- 항목";
        let r = split_line(line, line.len());
        match r {
            SplitResult::Split {
                current,
                next,
                next_caret,
            } => {
                assert_eq!(current, "\t- 항목");
                assert_eq!(next, "\t- ");
                assert_eq!(next_caret, "\t- ".len());
            }
            other => panic!("Split 이어야 한다: {other:?}"),
        }
    }

    #[test]
    fn split_on_empty_list_item_exits_list() {
        // Why: 빈 항목에서 Enter 는 새 항목이 아니라 "목록 탈출"이어야 한다 (명세 §1.5.7).
        let r = split_line("\t\t- ", 4);
        assert_eq!(
            r,
            SplitResult::ExitList {
                current: "\t".to_string()
            },
            "마커 제거 + 깊이 1단계 감소"
        );
    }

    #[test]
    fn insert_tab_only_inside_leading_whitespace() {
        assert_eq!(insert_tab("\t- a", 1), Some(("\t\t- a".to_string(), 2)));
        assert_eq!(
            insert_tab("abc", 1),
            None,
            "본문 안에서는 깊이를 바꾸지 않는다"
        );
        assert_eq!(insert_tab("\t- a", 3), None);
    }

    #[test]
    fn outdent_removes_one_level_or_none() {
        assert_eq!(outdent("\t\t- a"), Some(("\t- a".to_string(), -1)));
        assert_eq!(outdent("    text"), Some(("text".to_string(), -4)));
        assert_eq!(outdent("- a"), None, "깊이 0 은 무동작");
        assert_eq!(outdent("  text"), None, "3공백은 한 단계가 아니다");
    }

    #[test]
    fn merge_strips_leading_whitespace() {
        assert_eq!(merge_lines("앞", "\t- 뒤"), "앞- 뒤");
        assert_eq!(merge_lines("앞", "뒤"), "앞뒤");
        assert!(is_ws_only("\t  "));
        assert!(!is_ws_only(""));
        assert!(!is_ws_only(" x"));
    }

    #[test]
    fn navigation_includes_list_and_quote_but_skips_table_and_code() {
        // 목록·인용(is_special=true)은 도달 가능해야 한다.
        assert!(!navigation_skips(false, false, true, true, false));
        // 코드/표 특수 줄은 계속 건너뛴다.
        assert!(navigation_skips(false, false, true, false, false));
        assert!(navigation_skips(true, false, true, false, false));
        // 표 시작줄·원문 모드는 언제나 도달 가능.
        assert!(!navigation_skips(false, true, true, false, false));
        assert!(!navigation_skips(true, false, true, false, true));
    }
}
