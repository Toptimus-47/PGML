//! PGML Editor — PGML 마크업 언어 에디터 애플리케이션.
//!
//! # 모듈
//!
//! - [`ui_renderer`] — AST → `Vec<ProcessedLine>` 변환 (UIRenderer)
//! - [`ui`] — 블록별 UI 렌더링 로직
//! - [`html_renderer`] — AST → HTML 변환
//! - [`markdown_renderer`] — AST → Markdown 변환
//! - [`pdf_renderer`] — AST → PDF 변환
//! - [`editor_adapter`] — ProcessedLine → Slint LineData 변환
//! - [`wrap`] — 사전 계산 래핑(WrappedRow) — ADR-S5 D2=A
//! - [`handlers`] — UI 콜백 핸들러
//! - [`config`] — 설정 관리
//! - [`paths`] — XDG·캐시·`.local_data` 경로 해석 (ADR-S7 §2.3)
//! - [`autosave`] — 자동 저장 판정·스냅샷 I/O (ADR-S7 §2.5)
//! - [`startup`] — 시작 시퀀스(경로 → prefs → 복구 검사 → 프롬프트 → 문서 결정 → 등록)
//! - [`cli`] — CLI 계약(초기 문서 인자 · `--version` · `--help`) — 배포 파이프라인 P0-1
//! - [`process_line`] — ProcessedLine 구조체

// Slint로 생성된 UI 타입(MainWindow, LineData, SpanData, SlintCell, TableRow)을 lib 루트에 노출한다.
// build.rs가 ui/editor.slint를 컴파일하고 include_modules!()가 이를 포함한다.
slint::include_modules!();

pub mod editor_adapter;
pub mod html_renderer;
pub mod indent_ops;
pub mod markdown_renderer;
pub mod pdf_renderer;
pub mod ui;
pub mod ui_renderer;
pub mod wrap;
// WS7-22 (UX3): 블록 서식(제목·목록·인용·코드) 순수 변환 — GUI 없이 회귀 고정.
pub mod block_ops;
pub mod config;
pub mod handlers;
pub mod paths;
// S8-1: 최근 문서 저장소 (ADR-S8 `D-S8-1=A` — 캐시 경로 위임).
pub mod recent;
// S8-3: i18n 코어 — 단일 `Strings` 구조체 + ko/en 카탈로그 (ADR-S8 §2.2).
pub mod autosave;
pub mod i18n;
// 배포 P0-1: OS 파일 연결이 넘기는 인자 계약 — GUI 없이 테스트로 고정한다.
pub mod cli;
pub mod process_line;
pub mod startup;

// Why: 원자적 쓰기 규칙(임시 파일 → rename)이 설정·파일 저장·자동 저장 3곳에서 필요해졌다.
//      복제된 구현이 서로 갈라지는 것을 막기 위해 크레이트 내부 전용으로 모은다.
mod fs_atomic;
pub mod table_editor;

#[cfg(test)]
mod startup_doc_tests {
    /// 폴백 문서가 파서를 통과해야 시작 시 '파싱 오류' 토스트가 뜨지 않는다 (Sprint 1 T9).
    #[test]
    fn embedded_welcome_doc_parses_cleanly() {
        let src = include_str!("../assets/welcome.pgml");
        assert!(
            pgml::parse_pgml(src).is_ok(),
            "welcome.pgml must parse without error"
        );
    }
}
