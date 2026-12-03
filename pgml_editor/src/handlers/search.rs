//! Find/Replace 코어 — Sprint 4 S4-6 / 결정 기록 D8=A, D9=A.
//!
//! 검색 대상은 `raw_lines`(원문)다. 표시 텍스트(AST 렌더)를 검색하면 원문 오프셋 역매핑이
//! 필요해지고 오매핑 시 엉뚱한 위치가 치환되므로 D8=A 로 배제했다.
//!
//! 매치는 바이트 오프셋으로 표현하며, 모든 경계는 `char_boundary` 검증을 통과해야 한다.
//! Slint/UI 에 의존하지 않으므로 GUI 없이 단위 테스트로 고정한다.

/// 하나의 매치 — 라인 인덱스와 바이트 범위.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MatchRange {
    pub line: usize,
    pub start: usize,
    pub end: usize,
}

/// 치환 문자열이 라인 모델을 깨는지 검사한다.
///
/// Why: 개행이 들어오면 1 라인 ↔ 1 TextInput 불변식이 깨져 편집기 모델이 손상된다.
fn is_line_safe(replacement: &str) -> bool {
    !replacement.contains('\n') && !replacement.contains('\r')
}

/// 문서 전체의 매치를 순서대로 나열한다(겹치지 않게 전진).
pub(crate) fn find_all(lines: &[String], query: &str) -> Vec<MatchRange> {
    let mut out = Vec::new();
    if query.is_empty() {
        return out;
    }
    for (li, line) in lines.iter().enumerate() {
        let mut offset = 0;
        while offset <= line.len() {
            let Some(pos) = line[offset..].find(query) else {
                break;
            };
            let start = offset + pos;
            let end = start + query.len();
            out.push(MatchRange {
                line: li,
                start,
                end,
            });
            // Why: 빈 query 는 위에서 배제되므로 end > start 가 보장된다. 그래도 전진을 보수적으로.
            offset = if end > start { end } else { start + 1 };
        }
    }
    out
}

/// `from` 이후 첫 매치를 찾는다. 문서 끝에 도달하면 처음으로 순환한다.
///
/// `from = None` 이면 문서 처음부터. `from` 은 직전 매치의 끝(`(line, end)`)을 넘기는 용도다.
pub(crate) fn find_from(
    lines: &[String],
    query: &str,
    from: Option<(usize, usize)>,
) -> Option<MatchRange> {
    let all = find_all(lines, query);
    let first = all.first().copied()?;
    match from {
        None => Some(first),
        Some((line, off)) => all
            .iter()
            .copied()
            .find(|m| m.line > line || (m.line == line && m.start >= off))
            .or(Some(first)), // 순환 — 마지막에서 다음 찾기 시 처음으로
    }
}

/// 지정 라인의 매치를 치환한다. 성공 시 `true`.
pub(crate) fn replace_at(line: &mut String, m: MatchRange, replacement: &str) -> bool {
    if !is_line_safe(replacement) {
        return false;
    }
    if m.start > m.end || m.end > line.len() {
        return false;
    }
    if !line.is_char_boundary(m.start) || !line.is_char_boundary(m.end) {
        return false;
    }
    line.replace_range(m.start..m.end, replacement);
    true
}

/// 모든 매치를 치환하고 치환 개수를 반환한다.
///
/// 개행 포함 치환 문자열은 라인 모델을 깨므로 **아무 것도 바꾸지 않고 0을 반환**한다.
pub(crate) fn replace_all(lines: &mut [String], query: &str, replacement: &str) -> usize {
    if query.is_empty() || !is_line_safe(replacement) {
        return 0;
    }
    let mut count = 0usize;
    for line in lines.iter_mut() {
        let mut offset = 0usize;
        loop {
            if offset > line.len() {
                break;
            }
            let Some(pos) = line[offset..].find(query) else {
                break;
            };
            let start = offset + pos;
            let end = start + query.len();
            line.replace_range(start..end, replacement);
            count += 1;
            // Why: 치환 결과를 다시 매치하지 않도록 치환 길이만큼 전진한다("a"→"aa" 무한 루프 방지).
            offset = start + replacement.len();
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handlers::history::History;

    fn lines(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn finds_multiple_matches_across_lines() {
        let doc = lines(&["foo bar foo", "baz", "foo"]);
        let all = find_all(&doc, "foo");
        assert_eq!(all.len(), 3);
        assert_eq!(
            all[0],
            MatchRange {
                line: 0,
                start: 0,
                end: 3
            }
        );
        assert_eq!(all[1].start, 8);
        assert_eq!(all[2].line, 2);
    }

    #[test]
    fn find_from_advances_and_wraps_around() {
        let doc = lines(&["a a", "a"]);
        let first = find_from(&doc, "a", None).unwrap();
        assert_eq!((first.line, first.start), (0, 0));

        let second = find_from(&doc, "a", Some((first.line, first.end))).unwrap();
        assert_eq!((second.line, second.start), (0, 2));

        let third = find_from(&doc, "a", Some((second.line, second.end))).unwrap();
        assert_eq!((third.line, third.start), (1, 0));

        // 마지막 매치 이후 → 처음으로 순환
        let wrapped = find_from(&doc, "a", Some((third.line, third.end))).unwrap();
        assert_eq!((wrapped.line, wrapped.start), (0, 0));
    }

    #[test]
    fn empty_query_never_matches() {
        let doc = lines(&["abc"]);
        assert!(find_all(&doc, "").is_empty());
        assert_eq!(find_from(&doc, "", None), None);
    }

    #[test]
    fn handles_multibyte_korean_query_and_offsets() {
        let doc = lines(&["가나다 한글", "한글 테스트"]);
        let all = find_all(&doc, "한글");
        assert_eq!(all.len(), 2);
        // 바이트 오프셋이 char boundary 여야 replace_at 이 성공한다.
        let mut target = doc[0].clone();
        assert!(replace_at(&mut target, all[0], "PGML"));
        assert_eq!(target, "가나다 PGML");
    }

    #[test]
    fn replace_at_rejects_newline_and_bad_boundaries() {
        let mut line = String::from("가나다");
        // 개행 포함 치환 금지 (라인 모델 보존)
        assert!(!replace_at(
            &mut line,
            MatchRange {
                line: 0,
                start: 0,
                end: 3
            },
            "x\ny"
        ));
        // 멀티바이트 중간 경계 거부 ("가" = 3바이트)
        assert!(!replace_at(
            &mut line,
            MatchRange {
                line: 0,
                start: 1,
                end: 3
            },
            "x"
        ));
        assert_eq!(line, "가나다", "실패 시 원문 보존");
    }

    #[test]
    fn replace_all_counts_and_does_not_rematch_replacement() {
        let mut doc = lines(&["a", "a a"]);
        // "a" → "aa" : 치환 결과를 다시 매치하면 무한 루프가 된다.
        let n = replace_all(&mut doc, "a", "aa");
        assert_eq!(n, 3);
        assert_eq!(doc, lines(&["aa", "aa aa"]));
    }

    #[test]
    fn replace_all_with_newline_is_rejected_entirely() {
        let mut doc = lines(&["a b"]);
        assert_eq!(replace_all(&mut doc, "a", "x\ny"), 0);
        assert_eq!(doc, lines(&["a b"]), "거부 시 문서 무변경");
    }

    /// SDD S4-6: 모두 바꾸기는 Undo 1회로 전체 복원되어야 한다.
    #[test]
    fn replace_all_is_one_undo_step() {
        let mut doc = lines(&["foo", "foo foo"]);
        let mut history = History::new(doc.clone());

        assert_eq!(replace_all(&mut doc, "foo", "bar"), 3);
        history.push(doc.clone(), None); // 치환 1회 = 이력 1스텝

        let restored = history.undo().expect("undo 가능해야 한다");
        assert_eq!(restored, lines(&["foo", "foo foo"]));
    }
}
