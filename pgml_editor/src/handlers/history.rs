//! Undo/Redo 이력 — Sprint 4 S4-5 / 결정 기록 D1~D4.
//!
//! Why: 전체 스냅샷은 편집 종류별 역연산 구현 없이 원문 무결성을 보장한다(D1=A).
//! 병합 규칙(D2=A)은 "동일 라인 + 500ms 창"이며, 비라인 단위(표 편집·치환)는 병합하지 않는다.
//!
//! 이 모듈은 UI/Slint 에 의존하지 않으므로 GUI 없이 단위 테스트로 불변식을 고정할 수 있다.

use std::time::{Duration, Instant};

/// 이력 깊이 상한 (D1=A). 초과 시 가장 오래된 상태를 드롭한다.
pub(crate) const HISTORY_DEPTH: usize = 100;
/// 동일 라인 연속 편집 병합 창 (D2=A).
pub(crate) const HISTORY_MERGE_WINDOW_MS: u64 = 500;

/// 스냅샷 기반 편집 이력.
///
/// `states` 는 문서 상태의 시간순 목록이며 `index` 는 현재 상태를 가리킨다.
/// 편집 후 상태를 push 하므로 `states[index]` 가 곧 현재 문서이고,
/// `undo` 는 `index` 를 감소시켜 이전 상태를 반환한다(왕복 손실 없음).
pub(crate) struct History {
    states: Vec<Vec<String>>,
    index: usize,
    last_line: Option<usize>,
    last_at: Option<Instant>,
}

impl History {
    /// 초기 문서 상태로 이력을 시작한다.
    pub(crate) fn new(initial: Vec<String>) -> Self {
        Self {
            states: vec![initial],
            index: 0,
            last_line: None,
            last_at: None,
        }
    }

    /// 문서를 새로 열거나 새로 만들 때 이력을 초기화한다.
    pub(crate) fn reset(&mut self, current: Vec<String>) {
        *self = Self::new(current);
    }

    /// 편집 후 상태를 기록한다.
    pub(crate) fn push(&mut self, state: Vec<String>, line: Option<usize>) {
        self.push_at(state, line, Instant::now());
    }

    /// 시각 주입 버전 — 병합 창 경계를 테스트에서 결정적으로 검증하기 위해 분리했다.
    fn push_at(&mut self, state: Vec<String>, line: Option<usize>, now: Instant) {
        let mergeable = matches!(
            (line, self.last_line, self.last_at),
            (Some(l), Some(prev), Some(at))
                if l == prev && now.duration_since(at) <= Duration::from_millis(HISTORY_MERGE_WINDOW_MS)
        );
        self.last_line = line;
        self.last_at = Some(now);

        if mergeable {
            // Why: 병합 중에는 undo 목표(직전 엔트리)를 유지하고 현재 엔트리만 최신화한다 (D2=A).
            self.states[self.index] = state;
            return;
        }

        self.states.truncate(self.index + 1); // 새 편집 → redo 브랜치 소거
        self.states.push(state);
        self.index += 1;

        if self.states.len() > HISTORY_DEPTH {
            self.states.remove(0);
            self.index -= 1;
        }
    }

    /// 이전 상태를 반환한다. 더 되돌릴 것이 없으면 `None`.
    pub(crate) fn undo(&mut self) -> Option<Vec<String>> {
        if self.index == 0 {
            return None;
        }
        self.index -= 1;
        self.break_merge_window(); // undo 직후 편집은 새 스텝으로 기록
        Some(self.states[self.index].clone())
    }

    /// 다음 상태를 반환한다. 더 나아갈 것이 없으면 `None`.
    pub(crate) fn redo(&mut self) -> Option<Vec<String>> {
        if self.index + 1 >= self.states.len() {
            return None;
        }
        self.index += 1;
        self.break_merge_window();
        Some(self.states[self.index].clone())
    }

    /// 현재 되돌릴 수 있는가 (테스트 관측용 — UI 활성화 판정에 재사용 예정).
    #[cfg(test)]
    pub(crate) fn can_undo(&self) -> bool {
        self.index > 0
    }

    /// 현재 다시 실행할 수 있는가 (테스트 관측용).
    #[cfg(test)]
    pub(crate) fn can_redo(&self) -> bool {
        self.index + 1 < self.states.len()
    }

    /// 보관 중인 상태 개수(테스트 관측용).
    #[cfg(test)]
    pub(crate) fn depth(&self) -> usize {
        self.states.len()
    }

    fn break_merge_window(&mut self) {
        self.last_line = None;
        self.last_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn undo_then_redo_restores_both_states() {
        let mut h = History::new(lines(&["a"]));
        h.push(lines(&["a", "b"]), Some(0));
        assert!(h.can_undo() && !h.can_redo());

        assert_eq!(h.undo(), Some(lines(&["a"])));
        assert!(h.can_redo());
        assert_eq!(h.redo(), Some(lines(&["a", "b"])));
    }

    #[test]
    fn undo_at_origin_and_redo_at_head_are_noop() {
        let mut h = History::new(lines(&["a"]));
        assert_eq!(h.undo(), None);
        assert_eq!(h.redo(), None);
    }

    #[test]
    fn new_edit_after_undo_truncates_redo_branch() {
        let mut h = History::new(lines(&["a"]));
        h.push(lines(&["a", "b"]), Some(0));
        h.push(lines(&["a", "b", "c"]), Some(1));
        assert_eq!(h.undo(), Some(lines(&["a", "b"])));

        h.push(lines(&["edited"]), Some(0));
        assert!(!h.can_redo(), "새 편집 후 redo 브랜치는 소거되어야 한다");
        assert_eq!(h.undo(), Some(lines(&["a", "b"])));
    }

    #[test]
    fn same_line_within_window_is_merged() {
        let mut h = History::new(lines(&["a"]));
        let t0 = Instant::now();
        h.push_at(lines(&["ab"]), Some(0), t0);
        h.push_at(lines(&["abc"]), Some(0), t0 + Duration::from_millis(100));

        assert_eq!(h.depth(), 2, "동일 라인 연속 편집은 1스텝으로 병합");
        assert_eq!(
            h.undo(),
            Some(lines(&["a"])),
            "병합 실행 전체가 한 번에 복원"
        );
    }

    #[test]
    fn same_line_outside_window_is_not_merged() {
        let mut h = History::new(lines(&["a"]));
        let t0 = Instant::now();
        h.push_at(lines(&["ab"]), Some(0), t0);
        h.push_at(
            lines(&["abc"]),
            Some(0),
            t0 + Duration::from_millis(HISTORY_MERGE_WINDOW_MS + 1),
        );

        assert_eq!(h.depth(), 3, "창을 벗어나면 별도 스텝");
        assert_eq!(h.undo(), Some(lines(&["ab"])));
    }

    #[test]
    fn non_line_units_never_merge() {
        let mut h = History::new(lines(&["a"]));
        let t0 = Instant::now();
        h.push_at(lines(&["x"]), None, t0);
        h.push_at(lines(&["y"]), None, t0 + Duration::from_millis(1));

        assert_eq!(h.depth(), 3, "표 편집·치환(None)은 병합 금지 (D2=A)");
    }

    #[test]
    fn depth_is_capped_and_oldest_dropped() {
        let mut h = History::new(lines(&["0"]));
        for i in 1..=(HISTORY_DEPTH + 20) {
            h.push(lines(&[&format!("{}", i)]), None);
        }
        assert_eq!(h.depth(), HISTORY_DEPTH, "깊이 상한 준수 (D1=A)");
        // 상한 유지 상태에서도 undo 는 계속 동작해야 한다.
        assert!(h.undo().is_some());
    }

    #[test]
    fn reset_clears_history() {
        let mut h = History::new(lines(&["a"]));
        h.push(lines(&["b"]), None);
        h.reset(lines(&["fresh"]));
        assert!(!h.can_undo());
        assert!(!h.can_redo());
        assert_eq!(h.depth(), 1);
    }
}
