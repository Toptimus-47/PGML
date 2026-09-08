//! UI 콜백 핸들러 — [`handlers`](crate::handlers) 모듈의 re-export.
//!
//! # 호환성
//!
//! `main.rs`에서 `mod editor_handlers;`로 import하므로
//! `pub use crate::handlers::EditorHandlers;`를 통해 이전과 동일한 경로를 제공한다.

pub use crate::handlers::EditorHandlers;
