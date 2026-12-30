//! 라인 편집 및 스타일 적용 핸들러.
//!
//! [`super::EditorHandlers`]에 메서드를 추가한다.

use crate::handlers::EditorHandlers;

impl EditorHandlers {
    pub(crate) fn handle_line_edited(&self, idx: i32, new_text: &str) {
        let idx = idx as usize;
        let mut lines = self.raw_lines.borrow_mut();

        let parts: Vec<String> = new_text.split('\n').map(|s| s.to_string()).collect();
        let parts = if parts.is_empty() {
            vec![String::new()]
        } else {
            parts
        };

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
            let (full_restore, line_text) = {
                let lines = self.raw_lines.borrow();
                (lines.join("\n"), lines[idx].clone())
            };
            ui.set_document_text(full_restore.into());
            // Why 편집 버퍼까지 미는가: 활성 라인 TextInput 은 `active-line-text` 양방향
            //      버퍼로 텍스트를 유지한다 — 모델 갱신(150ms) 전에 눌러 주지 않으면
            //      Tab 문자와 캐럿 이동이 화면에 보이지 않는다.
            ui.set_active_line_idx(idx as i32);
            ui.set_restore_cursor_idx(idx as i32);
            ui.set_restore_cursor_pos(caret as i32);
            ui.set_active_line_text(line_text.into());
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
            let (full_restore, line_text) = {
                let lines = self.raw_lines.borrow();
                (lines.join("\n"), lines[idx].clone())
            };
            ui.set_document_text(full_restore.into());
            ui.set_active_line_idx(idx as i32);
            ui.set_restore_cursor_idx(idx as i32);
            ui.set_restore_cursor_pos((cursor_pos + delta).max(0));
            ui.set_active_line_text(line_text.into());
        }
    }

    /// 선택/캐럿 위치에 인라인 서식을 적용한다 — **토글** 의미론.
    ///
    /// # 계약
    ///
    /// - 선택이 이미 `open…close` 로 감싸져 있으면 태그를 **제거**한다(MV-ED-04 부분 해제).
    /// - 캐럿이 해당 속성이 열린 구간 안이면 닫는 태그만 삽입해 서식을 끝낸다.
    /// - 표 구조 라인에는 절대 태그를 넣지 않는다 — 표 여는 태그를 감싸면 파서가 표를
    ///   잃고 `[/TL]` 이 짝 없는 닫기 태그가 되어 문서 전체가 파싱 오류로 번진다(MV-RD-05).
    ///   포커스된 셀이 있으면 셀 내용에 서식을 적용한다(위임).
    /// - 포커스된 TextInput 버퍼가 있으면 그 버퍼를 원본으로 쓴다 — 한글 IME 조합 중에는
    ///   `raw_lines` 가 아직 조합 문자를 반영하지 못한다(MV-ED-05).
    pub(crate) fn apply_tag(&self, open_tag: &str, close_tag: &str) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let current_line_idx = (ui.get_current_line() - 1).max(0) as usize;

        // 표 포커스 — 셀에 위임 (표 구조 라인 오염 방지).
        let table_line = ui.get_active_table_line();
        let table_row = ui.get_active_table_row();
        let table_col = ui.get_active_table_col();
        if table_line > 0
            && (table_line - 1) as usize == current_line_idx
            && table_row >= 0
            && table_col >= 0
        {
            self.apply_tag_to_table_cell(current_line_idx, open_tag, close_tag);
            return;
        }

        // Why 라이브 버퍼 우선인가: 조합 중인 IME 문자열은 UI 버퍼에만 존재한다.
        let live = (ui.get_active_line_idx() == current_line_idx as i32)
            .then(|| ui.get_active_line_text().to_string());
        let source = match live {
            Some(t) => t,
            None => match self.raw_lines.borrow().get(current_line_idx) {
                Some(t) => t.clone(),
                None => return,
            },
        };

        // Why: 음수 오프셋(초기값 0 미동기화 상태 포함)을 0으로 클램프해
        //      `as usize` 캐스팅 폭주를 막는다 (WS4).
        let cursor = ui.get_active_cursor_position().max(0) as usize;
        let anchor = ui.get_active_selection_anchor().max(0) as usize;

        // Why: 범위 판정을 순수 함수에 위임하는가 — 앵커 미동기화 회귀를
        //      GUI 없이 재현 테스트로 고정하려면 UI 핸들 없이 호출 가능해야 한다 (WS4).
        let Some(applied) = apply_inline_toggle(&source, cursor, anchor, open_tag, close_tag)
        else {
            return;
        };

        {
            let mut lines = self.raw_lines.borrow_mut();
            if current_line_idx >= lines.len() {
                return;
            }
            lines[current_line_idx] = applied.text.clone();
        }
        *self.is_dirty.borrow_mut() = true;
        self.push_history(Some(current_line_idx)); // S4-5: 태그 적용 훅

        // Why 순서가 계약인가: TextInput 은 `active-line-text` 가 바뀐 **그 순간** `changed text`
        //      핸들러에서 restore-* 오프셋을 적용한다. 복원 값을 먼저 예약해야 캐럿이 살아남는다.
        ui.set_active_line_idx(current_line_idx as i32);
        ui.set_restore_cursor_idx(current_line_idx as i32);
        ui.set_restore_cursor_pos(applied.caret as i32);
        if applied.selection_start < applied.selection_end {
            ui.set_restore_selection_start(applied.selection_start as i32);
            ui.set_restore_selection_end(applied.selection_end as i32);
        } else {
            ui.set_restore_selection_start(-1);
            ui.set_restore_selection_end(-1);
        }
        // 즉시 반영 — 단방향 바인딩 시절에는 이 쓰기가 다음 모델 갱신까지 화면에 도달하지 못했다.
        ui.set_active_line_text(applied.text.clone().into());
        ui.set_active_cursor_position(applied.caret as i32);
        ui.set_active_selection_anchor(applied.selection_start as i32);

        self.sync_document();
        // Why 동기 갱신인가: 디바운스(150ms) 동안 비활성 라인 프리뷰가 옛 서식을 유지하면
        //      사용자는 "적용되지 않았다"고 판단한다.
        self.refresh_model();
    }

    /// 라인 단위 변환 공통 경로 — 선행 태그/표식 토글(블록 서식) 전용 (WS7-22).
    ///
    /// Why 단일 경로인가: 제목·목록·인용은 **한 줄만** 바뀌므로 편집·이력·캐럿 복원 계약이
    ///      완전히 같다. 각각 구현하면 IME 라이브 버퍼 우선 규칙이 한 곳만 어긋난다.
    fn apply_line_transform<F>(&self, transform: F)
    where
        F: Fn(&str) -> Option<String>,
    {
        let Some(ui) = self.ui.upgrade() else { return };
        let idx = (ui.get_current_line() - 1).max(0) as usize;

        // Why 라이브 버퍼 우선인가: 조합 중인 IME 문자열은 UI 버퍼에만 존재한다(MV-ED-05).
        let live =
            (ui.get_active_line_idx() == idx as i32).then(|| ui.get_active_line_text().to_string());
        let source = match live {
            Some(t) => t,
            None => match self.raw_lines.borrow().get(idx) {
                Some(t) => t.clone(),
                None => return,
            },
        };

        let Some(new_text) = transform(&source) else {
            return;
        };
        {
            let mut lines = self.raw_lines.borrow_mut();
            if idx >= lines.len() {
                return;
            }
            lines[idx] = new_text.clone();
        }
        *self.is_dirty.borrow_mut() = true;
        self.push_history(Some(idx));
        self.request_refresh();

        // 캐럿은 기존 위치를 보존하되 새 길이로 클램프한다(접두 삽입으로 오프셋이 밀린다).
        let caret = (ui.get_active_cursor_position().max(0) as usize).min(new_text.len());
        ui.set_active_line_idx(idx as i32);
        ui.set_restore_cursor_idx(idx as i32);
        ui.set_restore_cursor_pos(caret as i32);
        ui.set_active_line_text(new_text.into());
        self.sync_document();
        self.refresh_model();
    }

    /// 제목 토글 — `[H1] → [H2] → [H3] → 해제` (WS7-22 / UX3).
    pub(crate) fn handle_toggle_heading(&self) {
        self.apply_line_transform(crate::block_ops::cycle_heading);
    }

    /// 목록 표식 토글 (WS7-22 / UX3).
    pub(crate) fn handle_toggle_list(&self) {
        self.apply_line_transform(crate::block_ops::toggle_list_marker);
    }

    /// 인용 표식 토글 (WS7-22 / UX3).
    pub(crate) fn handle_toggle_quote(&self) {
        self.apply_line_transform(crate::block_ops::toggle_quote_marker);
    }

    /// 코드 블록 토글 — **줄 수가 변한다**: `[CD]`/`[/CD]` 를 각각 한 줄로 삽입/제거하고,
    /// 이력은 문서 전체 1스텝으로 남긴다(format 명령과 같은 규약).
    pub(crate) fn handle_toggle_code_block(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let idx = (ui.get_current_line() - 1).max(0) as usize;
        let snapshot = self.raw_lines.borrow().clone();
        let Some(edit) = crate::block_ops::toggle_code_block(&snapshot, idx) else {
            return;
        };
        let caret_line = edit.caret_line;
        {
            let mut lines = self.raw_lines.borrow_mut();
            *lines = edit.lines;
        }
        *self.is_dirty.borrow_mut() = true;
        self.push_history(None);
        self.request_refresh();

        let full = self.raw_lines.borrow().join("\n");
        ui.set_document_text(full.into());
        ui.set_active_line_idx(caret_line as i32);
        ui.set_restore_cursor_idx(caret_line as i32);
        ui.set_restore_cursor_pos(0);
        self.sync_document();
        self.refresh_model();
    }

    pub(crate) fn handle_split_line(&self, idx: i32, cursor_offset: i32) {
        use crate::indent_ops::{SplitResult, split_line};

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
                        // Why 동기 모델 갱신인가: `current-line` 이 바뀌면 새 TextInput 이 생성되며
                        //      `init` 에서 모델의 `raw-text` 를 편집 버퍼로 복사한다. 디바운스에
                        //      맡기면 새 줄 버퍼가 낡은 행 텍스트로 시작해 입력이 유실된다.
                        self.refresh_model();

                        ui.set_current_line((idx + 1) as i32);
                        ui.set_active_cursor_position(0);
                        ui.set_active_selection_anchor(0);
                    }
                    SplitResult::Split {
                        current,
                        next,
                        next_caret,
                    } => {
                        lines[idx] = current;
                        lines.insert(idx + 1, next);
                        drop(lines);
                        *self.is_dirty.borrow_mut() = true;
                        self.push_history(Some(idx)); // S4-5: 라인 분할 훅
                        self.sync_document();
                        // Why 동기 모델 갱신인가: 새 줄 TextInput 의 init 이 최신 행 텍스트를
                        //      읽도록 한다 — 낡은 행 텍스트로 시작하면 첫 타이핑이 앞 내용을 덮는다.
                        self.refresh_model();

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
                        // Why 동기 갱신: 같은 줄 편집 버퍼(active-line-text)를 최신 원문으로 맞춘다.
                        self.refresh_model();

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
                // Why 동기 갱신: 병합으로 줄 수가 줄어든다 — 디바운스 전에 모델을 맞춰야
                //      새 활성 줄 TextInput 이 올바른 원문으로 시작한다.
                self.refresh_model();

                ui.set_current_line(idx as i32);
                ui.set_active_cursor_position(prev_len as i32);
                ui.set_active_selection_anchor(prev_len as i32);
            }
        }
    }
}

/// 인라인 서식 적용 결과 — 원문·캐럿·선택 구간(모두 **바이트 오프셋**).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TagApply {
    pub(crate) text: String,
    pub(crate) caret: usize,
    pub(crate) selection_start: usize,
    pub(crate) selection_end: usize,
}

/// 인라인 서식을 **토글** 적용한다. 범위 초과·문자 경계 위반이면 `None`(원본 보존).
///
/// # 왜 순수 함수인가
///
/// `apply_tag()` 는 Slint 핸들에 의존해 GUI 없이 검증할 수 없다. 토글 규칙(감싸기/해제/부분
/// 해제)을 분리해야 수동 검증 MV-ED-02~MV-ED-04 의 회귀를 단위 테스트로 고정할 수 있다.
///
/// # 토글 규칙
///
/// 1. 선택이 `open…close` 로 감싸져 있으면 → 태그 제거.
/// 2. 선택 **바깥**에 `open`/`close` 가 붙어 있으면 → 그 태그 제거.
/// 3. 그 외 선택 → `open`+`close` 로 감싸고 내부 텍스트를 다시 선택한다.
/// 4. 빈 선택(캐럿) + 해당 속성이 열린 구간 → 닫는 태그만 삽입(부분 해제).
/// 5. 빈 선택 + 닫힌 상태 → 빈 쌍을 삽입하고 캐럿을 두 태그 사이에 둔다.
pub(crate) fn apply_inline_toggle(
    text: &str,
    start: usize,
    end: usize,
    open: &str,
    close: &str,
) -> Option<TagApply> {
    if start > text.len() || end > text.len() {
        return None;
    }
    if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
        return None;
    }
    let (lo, hi) = if start <= end {
        (start, end)
    } else {
        (end, start)
    };

    if hi > lo {
        let sel = &text[lo..hi];
        // 1) 선택 자체가 감싸진 경우 — 태그 제거.
        if hi - lo >= open.len() + close.len() && sel.starts_with(open) && sel.ends_with(close) {
            let inner_lo = lo + open.len();
            let inner_hi = hi - close.len();
            if text.is_char_boundary(inner_lo) && text.is_char_boundary(inner_hi) {
                let mut out = String::with_capacity(text.len() - open.len() - close.len());
                out.push_str(&text[..lo]);
                out.push_str(&text[inner_lo..inner_hi]);
                out.push_str(&text[hi..]);
                return Some(TagApply {
                    text: out,
                    caret: inner_hi - open.len(),
                    selection_start: lo,
                    selection_end: inner_hi - open.len(),
                });
            }
        }

        // 2) 선택 바깥에 태그가 붙은 경우 — 바깥 태그 제거.
        if lo >= open.len()
            && hi + close.len() <= text.len()
            && text[..lo].ends_with(open)
            && text[hi..].starts_with(close)
        {
            let outer_lo = lo - open.len();
            let outer_hi = hi + close.len();
            if text.is_char_boundary(outer_lo) && text.is_char_boundary(outer_hi) {
                let mut out = String::with_capacity(text.len() - open.len() - close.len());
                out.push_str(&text[..outer_lo]);
                out.push_str(&text[lo..hi]);
                out.push_str(&text[outer_hi..]);
                return Some(TagApply {
                    text: out,
                    caret: hi - open.len(),
                    selection_start: outer_lo,
                    selection_end: hi - open.len(),
                });
            }
        }

        // 3) 감싸기.
        let mut out = String::with_capacity(text.len() + open.len() + close.len());
        out.push_str(&text[..lo]);
        out.push_str(open);
        out.push_str(sel);
        out.push_str(close);
        out.push_str(&text[hi..]);
        let inner = lo + open.len();
        return Some(TagApply {
            text: out,
            caret: hi + open.len(),
            selection_start: inner,
            selection_end: hi + open.len(),
        });
    }

    // 4) 캐럿 + 속성이 열린 구간 → 닫는 태그 삽입(부분 해제).
    if attr_open_at(text, lo, close) {
        let mut out = String::with_capacity(text.len() + close.len());
        out.push_str(&text[..lo]);
        out.push_str(close);
        out.push_str(&text[lo..]);
        let caret = lo + close.len();
        return Some(TagApply {
            text: out,
            caret,
            selection_start: caret,
            selection_end: caret,
        });
    }

    // 5) 캐럿 + 닫힌 상태 → 빈 쌍 삽입, 캐럿은 태그 사이.
    let mut out = String::with_capacity(text.len() + open.len() + close.len());
    out.push_str(&text[..lo]);
    out.push_str(open);
    out.push_str(close);
    out.push_str(&text[lo..]);
    let caret = lo + open.len();
    Some(TagApply {
        text: out,
        caret,
        selection_start: caret,
        selection_end: caret,
    })
}

/// `caret` 앞까지의 태그를 스캔해 **해당 속성이 열려 있는지** 판정한다.
///
/// `[/TC]`·`[/]` 는 모든 속성을 일괄 해제하므로 깊이를 0으로 리셋한다 — 이 규칙이 없으면
/// 일괄 해제 뒤의 캐럿을 "아직 열림"으로 오판해 닫는 태그만 삽입하게 된다.
fn attr_open_at(text: &str, caret: usize, close: &str) -> bool {
    let Some(name) = attr_name_of_close(close) else {
        return false;
    };
    let head = &text[..caret];
    let mut depth = 0usize;
    let mut i = 0usize;
    while let Some(rel) = head[i..].find('[') {
        let start = i + rel;
        let Some(rel_end) = head[start..].find(']') else {
            break;
        };
        let end = start + rel_end;
        let inner = head[start + 1..end].trim();
        let upper = inner.to_uppercase();
        if upper == "/TC" || upper == "/" {
            depth = 0;
        } else if let Some(rest) = upper.strip_prefix('/') {
            if attr_token_matches(rest.trim(), &name) {
                depth = 0;
            }
        } else if attr_tokens_contain(&upper, &name) {
            depth += 1;
        }
        i = end + 1;
    }
    depth > 0
}

/// 닫는 태그 문자열(`[/B]`)에서 정규 속성명(`B`)을 얻는다.
fn attr_name_of_close(close: &str) -> Option<String> {
    let inner = close.trim().trim_start_matches('[').trim_end_matches(']');
    let name = inner.trim_start_matches('/').trim().to_uppercase();
    if name.is_empty() { None } else { Some(name) }
}

/// 단일 토큰이 속성 별칭(`굵게` 등)과 일치하는가.
fn attr_token_matches(token: &str, name: &str) -> bool {
    match name {
        "B" => matches!(token, "B" | "굵게"),
        "I" => matches!(token, "I" | "기울임"),
        "UL" | "U" => matches!(token, "UL" | "U" | "밑줄"),
        // Why 접두 판정인가 (WS7-22): 색상 여는 태그는 `[C=red]`·`[C(255,0,0)]`·`[RGB(…)]`·
        //      `[HEX(…)]` 4형식이라 토큰 완전 일치로는 "열림"을 인식하지 못해, 캐럿 토글이
        //      닫기 대신 새 여는 태그를 또 넣는다(부분 해제 불가).
        "C" => {
            token == "C"
                || token.starts_with("C=")
                || token.starts_with("C(")
                || token.starts_with("RGB(")
                || token.starts_with("HEX(")
        }
        _ => token == name,
    }
}

/// 복합 속성 태그 본문(`B, I`, `B I`, `C(255,0,0)`)에 해당 속성이 포함되는가.
///
/// Why 괄호 인식 분해인가 (WS7-22): `[RGB(255,0,0)]` 은 쉼표가 **색상 인자 구분자**다.
///      단순 쉼표 분해로는 토큰이 `RGB(255`/`0`/`0)` 로 쪼개져 색상 속성을 인식하지 못하고,
///      캐럿 토글이 닫기 대신 새 여는 태그를 또 삽입한다.
fn attr_tokens_contain(upper_inner: &str, name: &str) -> bool {
    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut depth = 0usize;
    for ch in upper_inner.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                cur.push(ch);
            }
            ' ' | ',' | '\t' if depth == 0 => {
                if !cur.trim().is_empty() {
                    tokens.push(cur.trim().to_string());
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        tokens.push(cur.trim().to_string());
    }
    tokens.iter().any(|t| attr_token_matches(t, name))
}

/// 표 셀 텍스트 하나에 대한 토글 — 셀 전체를 감싸거나 감싼 태그를 제거한다.
///
/// Why 선택 오프셋을 쓰지 않는가: 표 셀 TextInput 은 선택 구간을 Rust 로 전달하지 않는다.
///      셀 단위 서식은 "셀 전체" 계약으로 두어 조용한 원본 변조를 피한다.
pub(crate) fn toggle_cell_format(cell: &str, open: &str, close: &str) -> String {
    if cell.len() >= open.len() + close.len() && cell.starts_with(open) && cell.ends_with(close) {
        return cell[open.len()..cell.len() - close.len()].to_string();
    }
    format!("{open}{cell}{close}")
}

#[cfg(test)]
mod tests {
    use super::{apply_inline_toggle, toggle_cell_format};

    /// 색상 여는 태그 4형식을 모두 "열림"으로 인식해 캐럿 토글이 **닫기**로 동작한다 (WS7-22).
    #[test]
    fn color_open_forms_are_recognized_for_caret_toggle() {
        // 캐럿은 항상 줄 끝(= 열린 구간 내부) — 닫는 태그가 끝에 붙어야 한다.
        for text in [
            "[C=red]빨강",
            "[RGB(255,0,0)]x",
            "[C(0,100,100,0)]x",
            "[HEX(AABBCC)]x",
        ] {
            let caret = text.len();
            let got =
                apply_inline_toggle(text, caret, caret, "[C=red]", "[/C]").expect("유효 범위");
            assert_eq!(
                got.text,
                format!("{text}[/C]"),
                "색상 여는 태그를 열림으로 인식하지 못했다 — '{text}'"
            );
        }
    }

    /// 취소선·강조도 속성별 닫기 태그로 선택 구간만 감싼다 (WS7-22).
    #[test]
    fn strike_and_highlight_wrap_selection_with_own_close_tags() {
        let strike = apply_inline_toggle("가나다", 3, 6, "[CL]", "[/CL]").expect("유효 범위");
        assert_eq!(strike.text, "가[CL]나[/CL]다");
        let hl = apply_inline_toggle("가나다", 0, 3, "[HL]", "[/HL]").expect("유효 범위");
        assert_eq!(hl.text, "[HL]가[/HL]나다");
    }

    /// UTF-8 문자 경계 위반·범위 초과는 부분 변조 대신 `None` 으로 거부한다.
    #[test]
    fn toggle_rejects_non_char_boundary_and_overflow() {
        // "한글" = 3바이트 + 3바이트. 1바이트 지점은 문자 경계가 아니다.
        assert_eq!(apply_inline_toggle("한글", 1, 2, "[B]", "[/B]"), None);
        // 범위 초과도 거부한다.
        assert_eq!(apply_inline_toggle("한글", 0, 7, "[B]", "[/B]"), None);
    }

    /// 역방향 선택도 min/max 로 정규화되어 선택 구간만 감싸진다 (MV-ED-02).
    #[test]
    fn toggle_wraps_reversed_selection() {
        let got = apply_inline_toggle("abc", 3, 1, "[B]", "[/B]").expect("유효 범위");
        assert_eq!(got.text, "a[B]bc[/B]");
        assert_eq!((got.selection_start, got.selection_end), (4, 6));
    }

    /// 선택이 이미 감싸져 있으면 태그를 제거한다 (MV-ED-04 부분 해제).
    #[test]
    fn toggle_removes_wrapping_tags_on_selection() {
        let got = apply_inline_toggle("[B]abc[/B]", 0, 10, "[B]", "[/B]").expect("유효 범위");
        assert_eq!(got.text, "abc");
        assert_eq!((got.selection_start, got.selection_end), (0, 3));
    }

    /// 선택 바깥에 붙은 태그도 제거한다 — 사용자가 안쪽만 선택한 경우.
    #[test]
    fn toggle_removes_surrounding_tags() {
        let got = apply_inline_toggle("[B]abc[/B]", 3, 6, "[B]", "[/B]").expect("유효 범위");
        assert_eq!(got.text, "abc");
    }

    /// 캐럿이 열린 구간 안이면 닫는 태그만 삽입한다 — "닫기 불가" 회귀 방지.
    #[test]
    fn toggle_at_caret_inserts_close_inside_open_region() {
        let got = apply_inline_toggle("[B]abc", 6, 6, "[B]", "[/B]").expect("유효 범위");
        assert_eq!(got.text, "[B]abc[/B]");
        assert_eq!(got.caret, 10, "캐럿은 삽입한 닫는 태그 뒤");
    }

    /// `[/TC]` 일괄 해제 뒤 캐럿은 "닫힘" 상태다 — 닫는 태그를 또 넣지 않는다.
    #[test]
    fn toggle_at_caret_treats_global_reset_as_closed() {
        let got = apply_inline_toggle("[B]ab[/TC]cd", 12, 12, "[B]", "[/B]").expect("유효 범위");
        assert_eq!(got.text, "[B]ab[/TC]cd[B][/B]");
        assert_eq!(got.caret, 15, "캐럿은 새 여는 태그 직후");
    }

    /// 캐럿만 있을 때는 빈 쌍을 삽입하고 캐럿을 두 태그 사이에 둔다 (MV-ED-03).
    #[test]
    fn toggle_at_caret_inserts_empty_pair() {
        let got = apply_inline_toggle("abc", 1, 1, "[I]", "[/I]").expect("유효 범위");
        assert_eq!(got.text, "a[I][/I]bc");
        assert_eq!(got.caret, 4);
    }

    /// 표 셀 토글 — 전체 감싸기/해제.
    #[test]
    fn cell_toggle_wraps_and_unwraps() {
        assert_eq!(toggle_cell_format("값", "[B]", "[/B]"), "[B]값[/B]");
        assert_eq!(toggle_cell_format("[B]값[/B]", "[B]", "[/B]"), "값");
    }
}
