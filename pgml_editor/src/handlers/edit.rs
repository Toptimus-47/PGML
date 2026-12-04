//! 라인 편집 및 스타일 적용 핸들러.
//!
//! [`super::EditorHandlers`]에 메서드를 추가한다.

use crate::handlers::EditorHandlers;

impl EditorHandlers {
    pub(crate) fn handle_line_edited(&self, idx: i32, new_text: &str) {
        let idx = idx as usize;
        let mut lines = self.raw_lines.borrow_mut();

        let parts: Vec<String> = new_text.split('\n').map(|s| s.to_string()).collect();
        let parts = if parts.is_empty() { vec![String::new()] } else { parts };

        if idx < lines.len() {
            lines.splice(idx..=idx, parts);
        } else {
            lines.extend(parts);
        }
        drop(lines);
        *self.is_dirty.borrow_mut() = true;
        self.push_history(Some(idx)); // S4-5: 라인 편집 훅
        self.sync_document();
    }

    pub(crate) fn handle_line_navigation(&self, current_line: i32, direction: i32) {
        let lines = self.raw_lines.borrow();
        if lines.is_empty() || direction == 0 {
            return;
        }

        // Why: 세대가 같으면 재파싱·재렌더를 생략한다 (S4-4). 파싱 실패 토스트는
        // 캐시 미스 경로(`rendered_lines`)에서 Sprint 1 T8 규칙대로 유지된다.
        let rendered = self.rendered_lines(&lines);

        let step = if direction < 0 { -1isize } else { 1isize };
        let mut target = (current_line - 1) as isize + step;

        if let Some(ui) = self.ui.upgrade() {
            let table_source_mode = ui.get_table_edit_mode() == 2;
            while target >= 0 && (target as usize) < lines.len() {
                let info = rendered.get(target as usize);
                let is_table = info.is_some_and(|l| l.is_table_content);
                let is_special = info.is_some_and(|l| l.is_special);
                let is_table_start = info.is_some_and(|l| l.is_table_start);
                // Why: 목록·인용 줄도 편집 대상이다 — 종전 `is_special` 일괄 스킵은 중첩 라인을
                //      키보드로 도달 불가하게 만들었다 (ADR-S6F §3.3-6, F10).
                let is_list_or_quote = info
                    .is_some_and(|l| l.is_unordered_list || l.is_ordered_list || l.is_blockquote);
                if crate::indent_ops::navigation_skips(
                    is_table,
                    is_table_start,
                    is_special,
                    is_list_or_quote,
                    table_source_mode,
                ) {
                    target += step;
                    continue;
                }
                if is_table_start {
                    ui.set_table_entry_direction(direction); // NEW: set entry direction before entering table
                }
                ui.set_current_line(target as i32 + 1);
                return;
            }
        }
    }

    pub(crate) fn handle_insert_tab(&self, idx: i32, cursor_pos: i32) {
        let idx = idx as usize;
        let mut lines = self.raw_lines.borrow_mut();
        if idx >= lines.len() {
            return;
        }
        let text = lines[idx].clone();
        let pos = cursor_pos.max(0) as usize;
        // Why: Tab 은 선행 화이트스페이스 구간에서만 깊이를 바꾼다 (명세 §1.5.7, F9).
        let Some((new_text, caret)) = crate::indent_ops::insert_tab(&text, pos) else {
            return;
        };
        lines[idx] = new_text;
        drop(lines);
        *self.is_dirty.borrow_mut() = true;
        self.push_history(Some(idx)); // S4-5: Tab 삽입 훅
        // Why: 편집 입력 경로는 디바운스 단일 진입점을 경유한다 (S4-3).
        self.request_refresh();
        if let Some(ui) = self.ui.upgrade() {
            let full_restore = self.raw_lines.borrow().join("\n");
            ui.set_document_text(full_restore.into());
            ui.set_restore_cursor_idx(idx as i32);
            ui.set_restore_cursor_pos(caret as i32);
        }
    }

    /// Shift+Tab — 선행 들여쓰기를 1단계 감소시킨다 (ADR-S6F `D4=B`, 명세 §1.5.7).
    ///
    /// Why: 깊이 감소를 키보드로 표현할 수단이 없으면 중첩을 해제하려면 줄 전체를 다시 써야 한다.
    pub(crate) fn handle_outdent(&self, idx: i32, cursor_pos: i32) {
        let idx = idx as usize;
        let mut lines = self.raw_lines.borrow_mut();
        if idx >= lines.len() {
            return;
        }
        let text = lines[idx].clone();
        let Some((new_text, delta)) = crate::indent_ops::outdent(&text) else {
            return; // 깊이 0 무동작
        };
        lines[idx] = new_text;
        drop(lines);
        *self.is_dirty.borrow_mut() = true;
        self.push_history(Some(idx)); // outdent 도 Undo 1스텝
        self.request_refresh();
        if let Some(ui) = self.ui.upgrade() {
            let full_restore = self.raw_lines.borrow().join("\n");
            ui.set_document_text(full_restore.into());
            ui.set_restore_cursor_idx(idx as i32);
            ui.set_restore_cursor_pos((cursor_pos + delta).max(0));
        }
    }

    pub(crate) fn apply_tag(&self, open_tag: &str, close_tag: &str) {
        if let Some(ui) = self.ui.upgrade() {
            let current_line_idx = (ui.get_current_line() - 1) as usize;
            let mut lines = self.raw_lines.borrow_mut();
            if current_line_idx < lines.len() {
                let text = lines[current_line_idx].clone();
                // Why: 음수 오프셋(초기값 0 미동기화 상태 포함)을 0으로 클램프해
                //      `as usize` 캐스팅 폭주를 막는다 (WS4).
                let cursor = ui.get_active_cursor_position().max(0) as usize;
                let anchor = ui.get_active_selection_anchor().max(0) as usize;

                // Why: 범위 판정을 순수 함수에 위임하는가 — 앵커 미동기화 회귀를
                //      GUI 없이 재현 테스트로 고정하려면 UI 핸들 없이 호출 가능해야 한다 (WS4).
                if let Some((new_text, new_cursor)) =
                    wrap_tag_range(&text, cursor, anchor, open_tag, close_tag)
                {
                    lines[current_line_idx] = new_text;
                    drop(lines);
                    *self.is_dirty.borrow_mut() = true;
                    self.push_history(Some(current_line_idx)); // S4-5: 태그 적용 훅
                    self.sync_document();

                    ui.set_active_cursor_position(new_cursor);
                    ui.set_active_selection_anchor(new_cursor);
                }
            }
        }
    }

    pub(crate) fn handle_split_line(&self, idx: i32, cursor_offset: i32) {
        use crate::indent_ops::{split_line, SplitResult};

        if let Some(ui) = self.ui.upgrade() {
            let idx = idx as usize;
            let cursor_offset = cursor_offset.max(0) as usize;
            let mut lines = self.raw_lines.borrow_mut();
            if idx < lines.len() {
                let current_text = lines[idx].clone();
                match split_line(&current_text, cursor_offset) {
                    // Why: 빈 목록 항목에서 Enter 는 새 줄이 아니라 "목록 탈출"이다 (명세 §1.5.7).
                    SplitResult::ExitList { current } => {
                        lines[idx] = current;
                        drop(lines);
                        *self.is_dirty.borrow_mut() = true;
                        self.push_history(Some(idx)); // Undo 1스텝
                        self.sync_document();

                        ui.set_current_line((idx + 1) as i32);
                        ui.set_active_cursor_position(0);
                        ui.set_active_selection_anchor(0);
                    }
                    SplitResult::Split { current, next, next_caret } => {
                        lines[idx] = current;
                        lines.insert(idx + 1, next);
                        drop(lines);
                        *self.is_dirty.borrow_mut() = true;
                        self.push_history(Some(idx)); // S4-5: 라인 분할 훅
                        self.sync_document();

                        ui.set_current_line((idx + 2) as i32);
                        // 캐럿은 승계된 접두부 끝(마커 뒤)에 놓는다.
                        ui.set_active_cursor_position(next_caret as i32);
                        ui.set_active_selection_anchor(next_caret as i32);
                    }
                }
            }
        }
    }

    pub(crate) fn handle_merge_line(&self, idx: i32) {
        use crate::indent_ops;

        if let Some(ui) = self.ui.upgrade() {
            let idx = idx as usize;
            let mut lines = self.raw_lines.borrow_mut();
            if idx > 0 && idx < lines.len() {
                let current_text = lines[idx].clone();

                // Why: 선행 ws 만 남은 줄에서 Backspace 는 병합이 아니라 깊이 감소가 우선이다 (명세 §1.5.7).
                if indent_ops::is_ws_only(&current_text) {
                    if let Some((dedented, _)) = indent_ops::outdent(&current_text) {
                        lines[idx] = dedented;
                        drop(lines);
                        *self.is_dirty.borrow_mut() = true;
                        self.push_history(Some(idx));
                        self.sync_document();

                        ui.set_current_line((idx + 1) as i32);
                        ui.set_active_cursor_position(0);
                        ui.set_active_selection_anchor(0);
                    }
                    return;
                }

                let prev_text = lines[idx - 1].clone();
                let prev_len = prev_text.len();

                // Why: 병합 시 잔여 들여쓰기를 제거해 탭이 텍스트 중간으로 유입되지 않게 한다 (F8).
                lines[idx - 1] = indent_ops::merge_lines(&prev_text, &current_text);
                lines.remove(idx);
                drop(lines);
                *self.is_dirty.borrow_mut() = true;
                self.push_history(Some(idx - 1)); // S4-5: 라인 병합 훅
                self.sync_document();

                ui.set_current_line(idx as i32);
                ui.set_active_cursor_position(prev_len as i32);
                ui.set_active_selection_anchor(prev_len as i32);
            }
        }
    }
}

/// 선택 범위를 여는/닫는 태그로 감싼 결과 `(새 라인 텍스트, 새 캐럿 바이트 오프셋)`.
///
/// # 왜 순수 함수로 분리하는가
///
/// [`apply_tag()`](EditorHandlers::apply_tag) 는 `self.ui.upgrade()`(Slint 핸들)에 의존해
/// 단위 테스트가 불가능하다. 범위 판정을 분리해야 "앵커가 커서와 동기화되지 않아 줄 선두부터
/// 태그가 감싸지는" 결함(WS4, `plan_suggested.md` §2 #6)을 GUI 없이 재현 테스트로 고정할 수 있다.
/// Sprint 7 의 `handlers::format::format_lines()` 순수 판정 선례를 따른다.
///
/// # 계약
///
/// - `start`/`end` 는 호출자가 정규화하지 않고 넘긴다 — **역방향 선택**(anchor > cursor) 허용.
/// - 범위 초과 또는 UTF-8 문자 경계 위반이면 `None`(부분 변조 금지 — 원본 라인 보존).
/// - 빈 선택(캐럿)은 캐럿이 **여는 태그 뒤**(두 태그 사이)에 남아 즉시 타이핑 가능해야 한다.
pub(crate) fn wrap_tag_range(
    text: &str,
    start: usize,
    end: usize,
    open: &str,
    close: &str,
) -> Option<(String, i32)> {
    if start > text.len() || end > text.len() {
        return None;
    }
    if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
        return None;
    }

    let (lo, hi) = if start <= end { (start, end) } else { (end, start) };

    let mut out = String::with_capacity(text.len() + open.len() + close.len());
    out.push_str(&text[..lo]);
    out.push_str(open);
    out.push_str(&text[lo..hi]);
    out.push_str(close);
    out.push_str(&text[hi..]);

    // Why: 빈 선택은 캐럿을 태그 "사이"에 두어야 이어서 입력한 텍스트가 감싸진다.
    //      선택이 있으면 캐럿은 닫는 태그 뒤로 이동한다(기존 동작 보존).
    let caret = if lo == hi {
        lo + open.len()
    } else {
        hi + open.len() + close.len()
    };

    Some((out, caret as i32))
}

#[cfg(test)]
mod tests {
    use super::wrap_tag_range;

    /// 캐럿 삽입(빈 선택): 캐럿은 여는 태그와 닫는 태그 **사이**에 남는다.
    #[test]
    fn test_wrap_tag_range_caret_only_inserts_between_tags() {
        let (text, caret) = wrap_tag_range("abc", 1, 1, "[B]", "[/B]").expect("유효 범위");
        assert_eq!(text, "a[B][/B]bc");
        assert_eq!(caret, 4, "캐럿은 여는 태그 직후(두 태그 사이)");
    }

    /// 역방향 선택(anchor > cursor): min/max 정규화로 선택 구간만 감싼다.
    /// Why: Slint 는 오른쪽에서 왼쪽으로 드래그하면 anchor 가 cursor 보다 커진다.
    #[test]
    fn test_wrap_tag_range_reversed_selection_normalizes() {
        let (text, caret) = wrap_tag_range("abc", 3, 1, "[B]", "[/B]").expect("유효 범위");
        assert_eq!(text, "a[B]bc[/B]");
        assert_eq!(caret, 10, "캐럿은 닫는 태그 뒤");
    }

    /// UTF-8 문자 경계 위반은 부분 변조 대신 `None` 으로 거부한다.
    #[test]
    fn test_wrap_tag_range_rejects_non_char_boundary() {
        // "한글" = 3바이트 + 3바이트. 1바이트 지점은 문자 경계가 아니다.
        assert_eq!(wrap_tag_range("한글", 1, 2, "[B]", "[/B]"), None);
        // 범위 초과도 거부한다.
        assert_eq!(wrap_tag_range("한글", 0, 7, "[B]", "[/B]"), None);
    }
}
