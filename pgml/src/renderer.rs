//! 렌더러 공개 API — [`span`](crate::span)의 re-export 허브.
//!
//! pgml 코어 크레이트에서는 `SpanData`, `CellData`, `escape_html`, `is_valid_html_color`,
//! 색 변환 유틸(`cmyk_to_rgb`, `named_color`)을 제공한다.
//! `ProcessedLine`은 pgml_editor 크레이트(`process_line.rs`)가 소유한다.

pub use crate::span::{
    SpanData, CellData, cmyk_to_rgb, escape_html, is_valid_html_color, named_color,
};
