//! 파일 저장/열기/내보내기 핸들러.
//!
//! [`super::EditorHandlers`]에 메서드를 추가한다.

use std::path::{Path, PathBuf};

use crate::autosave::{SnapshotDeleteTrigger, now_ms};
use crate::handlers::EditorHandlers;
use crate::pdf_renderer::FontStatus;
use pgml::Renderer;

/// 내보내기 대상 포맷 (S5-7 / ADR-S5 F2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExportFormat {
    Html,
    Markdown,
}

impl ExportFormat {
    /// 토스트/메뉴에 쓰는 표시명.
    pub(crate) fn label(self) -> &'static str {
        match self {
            ExportFormat::Html => "HTML",
            ExportFormat::Markdown => "Markdown",
        }
    }

    /// 저장 대화상자 필터 (설명, 확장자).
    fn dialog_filter(self) -> (&'static str, &'static str) {
        match self {
            ExportFormat::Html => ("HTML", "html"),
            ExportFormat::Markdown => ("Markdown", "md"),
        }
    }

    fn default_file_name(self) -> &'static str {
        match self {
            ExportFormat::Html => "output.html",
            ExportFormat::Markdown => "output.md",
        }
    }
}

/// 내보내기 실패 사유 — **로케일 중립**이다 (S8-4).
///
/// Why 문구를 여기서 만들지 않는가: 이 함수는 순수 함수로 남아야 실패 정책을 단위 테스트로
/// 고정할 수 있고(ADR-S5 §2.4), 사용자향 문구는 카탈로그가 소유해야 로케일을 탈 수 있다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ExportError {
    /// 파싱 실패 — 원인 문자열(`pgml::ParseError`).
    Parse(String),
    /// 렌더 실패 — 원인 문자열(`pgml::RenderError`).
    Render(String),
}

impl ExportError {
    /// 원인 문구(로케일 중립).
    pub(crate) fn cause(&self) -> &str {
        match self {
            Self::Parse(m) | Self::Render(m) => m,
        }
    }

    /// 토스트 카탈로그 키 — 실패 종류별 문구를 고른다.
    pub(crate) fn toast_key(&self) -> &'static str {
        match self {
            Self::Parse(_) => "toast.export_parse_failed",
            Self::Render(_) => "toast.export_failed",
        }
    }
}

/// 파싱 → 렌더까지의 내보내기 코어. 성공 시 파일에 쓸 문자열을 돌려준다.
///
/// Why: rfd 대화상자·토스트와 분리한 순수 함수여야 단위 테스트로 실패 정책
/// ("파싱 오류 시 파일 미생성") 을 검증할 수 있다 (ADR-S5 §2.4).
pub(crate) fn export_document(source: &str, format: ExportFormat) -> Result<String, ExportError> {
    let doc = pgml::parse_pgml(source).map_err(|e| ExportError::Parse(e.to_string()))?;
    let rendered = match format {
        ExportFormat::Html => crate::html_renderer::HtmlRenderer.render(&doc),
        // Why: Markdown 은 Color/Highlight 를 인라인 HTML 로 보존한다 (F3-3).
        ExportFormat::Markdown => crate::markdown_renderer::MarkdownRenderer.render(&doc),
    };
    rendered.map_err(|e| ExportError::Render(e.to_string()))
}

/// 모든 개행(CRLF/CR)을 LF로 정규화한다.
/// Why: 파일 열기 시 `split('\n')`만 쓰면 Windows 개행의 '\r'이 각 라인 끝에 잔존한다.
/// Why: 정본 구현은 코어(`pgml::format`)다 — S7-3a 포맷터와 파일 열기가 같은 규칙을 쓴다(중복 구현 금지).
pub(crate) fn normalize_newlines(input: &str) -> String {
    pgml::format::normalize_newlines(input)
}

/// 원자적 저장: 같은 디렉터리에 임시 파일을 쓴 뒤 `rename`으로 교체한다.
/// Why: 저장 도중 실패해도 원본을 보존하고, 부분 기록으로 인한 파일 손상을 막는다 (WS1).
/// Why: 구현 정본은 [`crate::fs_atomic`] 이다 — 설정·자동 저장과 같은 규칙을 공유한다.
pub(crate) fn atomic_write(path: &Path, content: &str) -> std::io::Result<()> {
    crate::fs_atomic::write_atomic(path, content)
}

impl EditorHandlers {
    pub(crate) fn handle_new_document(&self) {
        if !self.confirm_save_if_dirty() {
            return;
        }
        if let Some(ui) = self.ui.upgrade() {
            ui.set_file_name("Untitled.pgml".into());
            // Why: 신규 문서는 저장 경로가 없다 → Save 시 Save As로 유도한다 (fs-save-path-001).
            *self.document_path.borrow_mut() = None;
            let mut lines = self.raw_lines.borrow_mut();
            lines.clear();
            lines.push(String::new());
            drop(lines);
            *self.is_dirty.borrow_mut() = false;
            // Why: 새 문서는 이전 문서의 이력을 이어받으면 안 된다 (S4-5).
            self.reset_history();
            // 삭제 조건 ② — 신규 문서는 이전 세션 스냅샷의 복구 대상이 아니다 (ADR-S7 §2.5).
            self.delete_snapshot(SnapshotDeleteTrigger::NewDocument);
            // Why: 문서 교체 — 이전 문서의 스냅샷 시각이 남으면 5초 스로틀에 걸린다 (S7-4c).
            self.reset_autosave_schedule();
            self.sync_document();
            ui.set_toast_message(self.tr("toast.new_document").into());
            ui.set_show_toast(true);
        }
    }

    pub(crate) fn handle_open_file(&self) {
        if !self.confirm_save_if_dirty() {
            return;
        }
        let Some(path) = rfd::FileDialog::new().pick_file() else {
            return;
        };
        self.open_document_from(&path);
    }

    /// 최근 문서 패널 클릭 — 인덱스로 경로를 해석해 열기 경로를 공유한다 (S8-1).
    ///
    /// Why 저장소를 다시 읽는가: UI 목록은 마지막 배포 시점의 사본이다. 그 사이 목록이 바뀌었거나
    /// 항목이 사라졌다면 stale 인덱스로 엉뚱한 파일을 열게 되므로, 범위 밖 인덱스는 무시하고
    /// 화면만 최신 목록으로 재배포한다.
    pub(crate) fn handle_recent_activated(&self, index: i32) {
        if index < 0 {
            return;
        }
        let entries = self.recent.load();
        let Some(entry) = entries.get(index as usize) else {
            self.refresh_recent_ui();
            return;
        };
        let path = PathBuf::from(&entry.path);
        // Why dirty 확인을 먼저: 대화상자에서 취소하면 열지 않아야 한다(파일 대화상자 경로와 동일 순서).
        if !self.confirm_save_if_dirty() {
            return;
        }
        self.open_document_from(&path);
    }

    /// 경로에서 문서를 읽어 편집기에 설치한다. 성공 시 최근 목록에 기록한다.
    ///
    /// Why 성공만 기록하는가: 실패한 열기는 "최근에 연 문서"가 아니다 (ADR-S8 §2.1).
    /// Why 기록 실패를 삼키는가: 최근 목록 쓰기 실패가 문서 열기를 막으면 본말이 뒤집힌다.
    pub(crate) fn open_document_from(&self, path: &Path) -> bool {
        let Some(ui) = self.ui.upgrade() else {
            return false;
        };
        match std::fs::read_to_string(path) {
            Ok(content) => {
                *self.is_dirty.borrow_mut() = false;
                let file_name = path
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or("Untitled.pgml");
                ui.set_file_name(file_name.into());
                // Why: 실제 저장 대상 경로를 기억한다. 표시명(basename)과 분리 (WS1).
                *self.document_path.borrow_mut() = Some(path.to_path_buf());
                // Why: CRLF/CR을 LF로 정규화해 '\r' 잔존을 제거 (T4)
                let normalized = normalize_newlines(&content);
                ui.set_document_text(normalized.clone().into());

                let mut lines = self.raw_lines.borrow_mut();
                lines.clear();
                for line in normalized.split('\n') {
                    lines.push(line.to_string());
                }
                if lines.is_empty() {
                    lines.push(String::new());
                }
                drop(lines);
                // Why: 다른 파일을 열면 이력은 새 문서 기준으로 초기화한다 (S4-5).
                self.reset_history();
                // Why: 문서 교체 — 스냅샷 스케줄도 새 문서 기준으로 되돌린다 (S7-4c).
                self.reset_autosave_schedule();
                self.sync_document();
                // S8-1: 열기 성공만 최근 목록에 기록하고 패널을 갱신한다.
                let _ = self.recent.record(path, now_ms());
                self.refresh_recent_ui();
                ui.set_toast_message(self.tr("toast.file_loaded").into());
                ui.set_show_toast(true);
                true
            }
            Err(e) => {
                // 삭제·이동된 파일은 목록에 남아 있다 — 실패를 1회 알리고 목록은 유지한다.
                ui.set_toast_message(
                    self.tr_fmt("toast.load_failed", &[("error", e.to_string())])
                        .into(),
                );
                ui.set_show_toast(true);
                false
            }
        }
    }

    pub(crate) fn handle_save(&self) {
        // Why: 저장 경로가 없으면 CWD에 쓰지 않고 Save As 대화상자로 유도한다 (fs-save-path-001).
        let target = self.document_path.borrow().clone();
        let Some(path) = target else {
            self.handle_save_as();
            return;
        };
        if let Some(ui) = self.ui.upgrade() {
            let content = self.raw_lines.borrow().join("\n");
            match atomic_write(&path, &content) {
                Ok(_) => {
                    *self.is_dirty.borrow_mut() = false;
                    // 삭제 조건 ① — 저장에 성공하면 스냅샷은 복구 대상이 아니다 (ADR-S7 §2.5).
                    self.delete_snapshot(SnapshotDeleteTrigger::SaveSucceeded);
                    // S8-1: 저장 성공도 최근 문서다 — 기록 실패는 무시한다.
                    let _ = self.recent.record(&path, now_ms());
                    self.refresh_recent_ui();
                    // 저장 성공으로 dirty 가 해제됐다 — Explorer 표시를 즉시 맞춘다 (S8-2).
                    self.refresh_explorer_ui();
                    let display = path
                        .file_name()
                        .and_then(|f| f.to_str())
                        .unwrap_or("Untitled.pgml");
                    ui.set_toast_message(
                        self.tr_fmt("toast.saved", &[("name", display.to_string())])
                            .into(),
                    );
                    ui.set_show_toast(true);
                }
                Err(e) => {
                    // Why: 실패 시 dirty 유지 — 변경 유실을 막고 재시도를 유도한다.
                    ui.set_toast_message(
                        self.tr_fmt("toast.save_failed", &[("error", e.to_string())])
                            .into(),
                    );
                    ui.set_show_toast(true);
                }
            }
        }
    }

    pub(crate) fn handle_save_as(&self) {
        if let Some(ui) = self.ui.upgrade()
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name(ui.get_file_name().to_string())
                .save_file()
        {
            let content = self.raw_lines.borrow().join("\n");
            match atomic_write(&path, &content) {
                Ok(_) => {
                    *self.is_dirty.borrow_mut() = false;
                    // 삭제 조건 ① — Save As 성공도 "정상 저장 성공"에 포함된다 (ADR-S7 §2.5).
                    self.delete_snapshot(SnapshotDeleteTrigger::SaveSucceeded);
                    let file_name = path
                        .file_name()
                        .and_then(|f| f.to_str())
                        .unwrap_or("Untitled.pgml");
                    ui.set_file_name(file_name.into());
                    // Why: Save As 후에는 이 경로가 이후 Save의 대상이 된다 (WS1).
                    *self.document_path.borrow_mut() = Some(path.clone());
                    // S8-1: Save As 성공도 최근 문서 기록 대상이다(ADR-S8 §2.1).
                    let _ = self.recent.record(&path, now_ms());
                    self.refresh_recent_ui();
                    // Save As 로 경로·dirty 가 바뀌었다 — Explorer 표시를 즉시 맞춘다 (S8-2).
                    self.refresh_explorer_ui();
                    ui.set_toast_message(self.tr("toast.saved_as").into());
                    ui.set_show_toast(true);
                }
                Err(e) => {
                    ui.set_toast_message(
                        self.tr_fmt("toast.save_failed", &[("error", e.to_string())])
                            .into(),
                    );
                    ui.set_show_toast(true);
                }
            }
        }
    }

    pub(crate) fn handle_export_pdf(&self) {
        if let Some(ui) = self.ui.upgrade()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .set_file_name("output.pdf")
                .save_file()
        {
            let raw_lines = self.raw_lines.borrow().clone();
            let src = raw_lines.join("\n");

            // Why: 파싱 실패 시 파일을 생성하지 않고 즉시 반환한다(§3.1 step 2).
            let doc = match pgml::parse_pgml(&src) {
                Ok(doc) => doc,
                Err(e) => {
                    ui.set_toast_message(
                        self.tr_fmt(
                            "toast.export_parse_failed",
                            &[
                                ("format", "PDF".to_string()),
                                ("error", e.to_string()),
                            ],
                        )
                        .into(),
                    );
                    ui.set_show_toast(true);
                    return;
                }
            };

            // Why: 단일 AST 경로 — 레거시 문자열 기반 익스포터 대신 PdfRenderer를 사용한다(§3.1).
            let renderer = crate::pdf_renderer::PdfRenderer;
            match renderer.render_with_outcome(&doc) {
                Ok(outcome) => {
                    // Why: 폰트 폴백(FallbackBuiltin)은 한글 두부 위험 → 별도 한글 경고 토스트(§3.1 step 4).
                    let is_fallback = matches!(outcome.font, FontStatus::FallbackBuiltin);
                    match std::fs::write(&path, outcome.bytes) {
                        Ok(_) => {
                            let key = if is_fallback {
                                "toast.pdf_font_fallback"
                            } else {
                                "toast.pdf_exported"
                            };
                            ui.set_toast_message(self.tr(key).into());
                            ui.set_show_toast(true);
                        }
                        Err(e) => {
                            ui.set_toast_message(
                                self.tr_fmt(
                                    "toast.export_failed",
                                    &[("format", "PDF".to_string()), ("error", e.to_string())],
                                )
                                .into(),
                            );
                            ui.set_show_toast(true);
                        }
                    }
                }
                Err(e) => {
                    ui.set_toast_message(
                        self.tr_fmt(
                            "toast.export_failed",
                            &[("format", "PDF".to_string()), ("error", e.to_string())],
                        )
                        .into(),
                    );
                    ui.set_show_toast(true);
                }
            }
        }
    }

    pub(crate) fn handle_export_html(&self) {
        self.handle_export_format(ExportFormat::Html);
    }

    pub(crate) fn handle_export_markdown(&self) {
        self.handle_export_format(ExportFormat::Markdown);
    }

    /// HTML/Markdown 공통 내보내기 경로 — [`Self::handle_export_pdf`] 패턴 복제 (ADR-S5 §2.4).
    fn handle_export_format(&self, format: ExportFormat) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let (filter_name, filter_ext) = format.dialog_filter();
        let Some(path) = rfd::FileDialog::new()
            .add_filter(filter_name, &[filter_ext])
            .set_file_name(format.default_file_name())
            .save_file()
        else {
            return;
        };

        let src = self.raw_lines.borrow().join("\n");
        // Why: 파싱/렌더 실패 시 파일을 만들지 않고 한글 토스트만 남긴다 (§2.4 실패 처리).
        let label = format.label().to_string();
        match export_document(&src, format) {
            Ok(content) => match std::fs::write(&path, content) {
                Ok(_) => {
                    ui.set_toast_message(
                        self.tr_fmt("toast.export_done", &[("format", label)]).into(),
                    );
                    ui.set_show_toast(true);
                }
                Err(e) => {
                    ui.set_toast_message(
                        self.tr_fmt(
                            "toast.export_failed",
                            &[("format", label), ("error", e.to_string())],
                        )
                        .into(),
                    );
                    ui.set_show_toast(true);
                }
            },
            Err(err) => {
                // Why 종류별 키인가: "파싱 오류"와 "렌더 실패"는 사용자가 취할 조치가 다르다.
                ui.set_toast_message(
                    self.tr_fmt(
                        err.toast_key(),
                        &[("format", label), ("error", err.cause().to_string())],
                    )
                    .into(),
                );
                ui.set_show_toast(true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ExportError, ExportFormat, atomic_write, export_document, normalize_newlines};
    use std::path::PathBuf;

    /// 테스트 전용 임시 디렉터리를 만든다 (실행마다 고유).
    fn unique_temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pgml_fs_{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_normalize_newlines_crlf_and_cr() {
        assert_eq!(normalize_newlines("a\r\nb\rc"), "a\nb\nc");
        assert_eq!(normalize_newlines("plain\nunix"), "plain\nunix");
    }

    #[test]
    fn test_open_save_roundtrip_preserves_trailing_newline() {
        // Why: CRLF를 LF로 정규화한 뒤 join('\n')해도 후행 개행이 보존되어야 한다(무손실 규칙).
        let raw = "line1\r\nline2\r\n";
        let normalized = normalize_newlines(raw);
        let lines: Vec<&str> = normalized.split('\n').collect();
        let rejoined = lines.join("\n");
        assert_eq!(rejoined, "line1\nline2\n");
        assert!(!rejoined.contains('\r'));
    }

    // ── fs-save-path-001: 원본 경로 저장 재현 테스트 ──────────────────

    #[test]
    fn test_save_targets_document_path_not_cwd() {
        // Why: 다른 디렉터리의 원본을 열고 저장하면 그 원본이 갱신되어야 한다(WS1 재현).
        let dir = unique_temp_dir("docpath");
        let doc = dir.join("a.pgml");
        std::fs::write(&doc, "original").unwrap();

        atomic_write(&doc, "edited content").unwrap();

        // 1) 원본이 갱신되었는가
        assert_eq!(std::fs::read_to_string(&doc).unwrap(), "edited content");
        // 2) CWD에 동명 파일이 생성되지 않았는가
        assert!(!std::path::Path::new("a.pgml").exists());
        // cleanup
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_atomic_write_leaves_no_temp_file() {
        let dir = unique_temp_dir("tmpclean");
        let doc = dir.join("b.pgml");
        atomic_write(&doc, "content").unwrap();

        // 임시 파일(.b.pgml.tmp)이 잔존하면 안 된다.
        let leftover: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp"))
            .collect();
        assert!(leftover.is_empty(), "temp file must be cleaned up");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_atomic_write_overwrites_existing() {
        let dir = unique_temp_dir("overwrite");
        let doc = dir.join("c.pgml");
        std::fs::write(&doc, "v1").unwrap();
        atomic_write(&doc, "v2").unwrap();
        assert_eq!(std::fs::read_to_string(&doc).unwrap(), "v2");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── S5-7: HTML/Markdown 내보내기 ─────────────────────────────────

    /// 유효 PGML 소스(헤더 + 굵게 + 표)를 만든다.
    fn sample_source() -> String {
        "[H1]제목\n\n[B]굵게[/TC] 본문\n\n[TL(표)]\na\tb\n[/TL]".to_string()
    }

    #[test]
    fn export_html_produces_document_shell() {
        let html = export_document(&sample_source(), ExportFormat::Html)
            .expect("유효 문서는 HTML 로 내보내져야 한다");
        assert!(html.starts_with("<!DOCTYPE html>"), "HTML 문서 셸 누락");
        assert!(html.contains("<h1>"), "헤더 매핑 누락");
        assert!(html.contains("<strong>"), "굵게 매핑 누락");
        assert!(html.contains("<table>"), "표 매핑 누락");
    }

    #[test]
    fn export_markdown_produces_markdown() {
        let md = export_document(&sample_source(), ExportFormat::Markdown)
            .expect("유효 문서는 Markdown 으로 내보내져야 한다");
        assert!(md.contains("# 제목"), "헤더 매핑 누락: {md}");
        assert!(md.contains("**굵게**"), "굵게 매핑 누락: {md}");
    }

    #[test]
    fn export_parse_error_is_reported_as_parse_kind_and_writes_nothing() {
        // Why: 실패 시 파일을 만들지 않는 정책(§2.4)은 코어가 Err 를 돌려주는 것으로 보장된다.
        // 닫히지 않은 코드 블록은 `UnclosedTag` 를 발생시킨다 (Sprint 2 정책 확정분).
        // Why 종류(kind) 검사인가: 문구는 로케일 카탈로그가 소유하므로 코어는 종류만 약속한다(S8-4).
        let broken = "[CD]\nunclosed code";
        for format in [ExportFormat::Html, ExportFormat::Markdown] {
            match export_document(broken, format) {
                Ok(_) => panic!("파싱 오류인데 성공으로 처리되었다: {format:?}"),
                Err(err) => {
                    assert!(
                        matches!(err, ExportError::Parse(_)),
                        "실패 종류가 Parse 가 아니다: {err:?}"
                    );
                    assert_eq!(err.toast_key(), "toast.export_parse_failed");
                    assert!(!err.cause().trim().is_empty(), "원인 문구가 비었다");
                }
            }
        }
    }
}
