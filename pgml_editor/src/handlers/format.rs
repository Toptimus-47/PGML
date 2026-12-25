//! 포맷 명령 핸들러 — Sprint 7 `S7-3b` / ADR-S7 §2.4 (`D-S7-4=A`).
//!
//! # 역할 경계
//!
//! 정규화 **규칙의 정본은 코어** [`pgml::format::normalize_lines()`] 다. 이 모듈은
//! "정규화 호출 + Undo 1스텝 + 토스트" 배선만 담당하며 규칙을 재구현하지 않는다.
//! Why: 규칙을 에디터에 복제하면 파일 열기(`normalize_newlines`)·포맷터가 서로 다른
//!      개행/공백 정책으로 갈라진다(S7-3a 에서 코어 위임으로 이미 단일화했다).
//!
//! # 이력 계약
//!
//! 포맷은 문서 전체 1회 변경이므로 [`EditorHandlers::push_history()`] 에 `None` 을 넘겨
//! **라인 병합을 비활성**한다(ADR-S7 §2.4). 병합을 허용하면 직전 타이핑과 포맷이 한 스텝으로
//! 합쳐져 Ctrl+Z 1회에 둘 다 사라진다.
//!
//! # 문자열 정책
//!
//! 포맷 결과 토스트는 ADR-S7 §2.6 예외 #4 이며 전부 `// i18n:S8` 마커를 부착한다.

use crate::handlers::EditorHandlers;

/// 포맷 판정 결과 — UI 없이 단위 테스트로 고정하기 위한 순수 반환형.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FormatOutcome {
    /// 정규화 결과가 원문과 동일 — 이력·dirty·모델을 건드리지 않는다.
    Unchanged,
    /// 변경된 라인 목록(정규화 결과).
    Changed(Vec<String>),
}

/// 원문 라인을 정규화하고 변경 여부를 판정한다(순수 함수).
///
/// Why: "변경 없음" 판정을 핸들러에서 분리해야 ① 불필요한 Undo 스텝·dirty 승격을 막고
///      ② GUI 없이 판정 불변식을 테스트로 고정할 수 있다.
pub(crate) fn format_lines(raw: &[String]) -> FormatOutcome {
    let formatted = pgml::format::normalize_lines(raw);
    if formatted == raw {
        FormatOutcome::Unchanged
    } else {
        FormatOutcome::Changed(formatted)
    }
}

impl EditorHandlers {
    /// 문서 전체를 보수적으로 정규화한다 (파일 메뉴 "Format Document").
    pub(crate) fn handle_format_document(&self) {
        let outcome = format_lines(&self.raw_lines.borrow());
        let Some(ui) = self.ui.upgrade() else {
            return;
        };

        match outcome {
            FormatOutcome::Unchanged => {
                // i18n:S8 — 포맷 결과 토스트는 카탈로그가 소유한다 (S8-4)
                ui.set_toast_message(self.tr("toast.format_unchanged").into());
                ui.set_show_toast(true);
            }
            FormatOutcome::Changed(formatted) => {
                {
                    // Why: `push_history` 가 `raw_lines` 를 다시 빌리므로 대입을 먼저 닫는다.
                    let mut lines = self.raw_lines.borrow_mut();
                    *lines = formatted;
                }
                *self.is_dirty.borrow_mut() = true;
                self.push_history(None); // 포맷 = 문서 전체 1스텝 (라인 병합 금지)
                self.sync_document();
                // Why 즉시 갱신인가: 포맷은 활성 라인 원문도 바꾼다 — 디바운스(150ms) 사이에
                //      편집 버퍼(active-line-text)가 옛 텍스트를 유지하면 사용자는 미적용으로 본다.
                self.refresh_model();
                self.sync_active_line_buffer();
                // i18n:S8 — 포맷 결과 토스트는 카탈로그가 소유한다 (S8-4)
                ui.set_toast_message(self.tr("toast.format_done").into());
                ui.set_show_toast(true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FormatOutcome, format_lines};

    fn lines(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    /// 이미 정규화된 문서는 "변경 없음"이어야 한다(Undo 스텝·dirty 미승격 계약).
    #[test]
    fn already_normalized_is_unchanged() {
        let raw = lines(&["[H1]제목", "", "본문"]);
        assert_eq!(format_lines(&raw), FormatOutcome::Unchanged);
    }

    /// 허용 규칙 1·2 — 후행 공백/탭 제거 (ADR-S7 §2.4).
    #[test]
    fn strips_trailing_whitespace() {
        let raw = lines(&["본문   ", "다음\t"]);
        assert_eq!(
            format_lines(&raw),
            FormatOutcome::Changed(lines(&["본문", "다음"]))
        );
    }

    /// 허용 규칙 3·4 — 연속 빈 줄 축약 + 선두 빈 줄 제거.
    #[test]
    fn collapses_blank_runs_and_leading_blanks() {
        let raw = lines(&["", "", "[H1]제목", "", "", "", "본문"]);
        assert_eq!(
            format_lines(&raw),
            FormatOutcome::Changed(lines(&["[H1]제목", "", "본문"]))
        );
    }

    /// 예외 구간 — 코드 블록 내부의 후행 공백은 의미를 가지므로 보존한다(§1.3·G9).
    #[test]
    fn preserves_code_block_content() {
        let raw = lines(&["[CD]", "let x = 1;   ", "[/CD]"]);
        assert_eq!(format_lines(&raw), FormatOutcome::Unchanged);
    }

    /// 예외 구간 — 표 말미 빈 셀 보존: 후행 탭 트리밍 금지(§1.6.2·ADR-004 G3).
    #[test]
    fn preserves_table_trailing_empty_cell() {
        let raw = lines(&["[TL]", "A\tB\t", "[/TL]"]);
        assert_eq!(format_lines(&raw), FormatOutcome::Unchanged);
    }

    /// 멱등 — 정규화 결과를 다시 포맷하면 변경이 없어야 한다(계약 §2.4 불변식).
    #[test]
    fn format_is_idempotent() {
        let raw = lines(&["  ", "본문  ", "", "", "[CD]", "코드  ", "[/CD]", ""]);
        // Why: `let-else` + `panic!` 대신 단언 매크로만 쓴다 — 편집 중 rust-analyzer 가
        //      `panic!` 의 발산 타입(`!`) 확장에 실패해 오탐 진단을 띄우는 사례가 있었다.
        let once = pgml::format::normalize_lines(&raw);
        assert!(
            matches!(format_lines(&raw), FormatOutcome::Changed(_)),
            "후행 공백이 있으므로 변경되어야 한다"
        );
        assert_ne!(once, raw, "정규화 결과는 원문과 달라야 한다");
        assert_eq!(format_lines(&once), FormatOutcome::Unchanged);
    }
}
