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
//! - [`handlers`] — UI 콜백 핸들러
//! - [`config`] — 설정 관리
//! - [`process_line`] — ProcessedLine 구조체

// Slint로 생성된 UI 타입(MainWindow, LineData, SpanData, SlintCell, TableRow)을 lib 루트에 노출한다.
// build.rs가 ui/editor.slint를 컴파일하고 include_modules!()가 이를 포함한다.
slint::include_modules!();

pub mod ui_renderer;
pub mod ui;
pub mod html_renderer;
pub mod markdown_renderer;
pub mod pdf_renderer;
pub mod editor_adapter;
pub mod handlers;
pub mod config;
pub mod process_line;
pub mod pdf_exporter;
pub mod table_editor;
pub mod table_handler;
pub mod legacy_renderer;
pub mod editor_handlers;
