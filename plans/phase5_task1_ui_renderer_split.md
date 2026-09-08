# Phase 5 — Task 5-1: `ui_renderer.rs` 블록 타입별 모듈 분리

## 목표

현재 1,199라인의 `src/parser/ui_renderer.rs`에서 블록 타입별 렌더링 로직을 별도 모듈로 추출하여,
`ui_renderer.rs`는 진입점(~200라인)만 남긴다.

## 현재 아키텍처

```
ui_renderer.rs (1,199 lines)
├── UIRenderer struct (L29)
├── impl UIRenderer { render_with_raw_lines() } (L31-96)
├── impl Renderer for UIRenderer { render() } (L99-109)
├── block_raw_line_count() (L112-143)     ← BlockType dispatch
├── block_to_lines_with_raw() (L146-487)  ← BlockType dispatch (huge match)
├── empty_processed_line() (L490-512)
├── block_to_lines() (L516-817)           ← BlockType dispatch (huge match)
├── split_inline_by_lines() (L820-855)
├── inline_spans_to_span_data() (L858-894)
├── color_val_to_string() (L897-904)
├── build_rich_text() (L907-913)
├── build_clean_text() (L916-918)
├── collect_list_item_text() (L923-935)
├── collect_cell_spans() (L938-943)
└── tests module (L946-1201)
```

## 대상 아키텍처

```
parser/
├── mod.rs                           (기존 + pub mod ui)
├── ui/
│   ├── mod.rs                       (모듈 선언 + re-exports)
│   ├── heading.rs                   (Heading + Paragraph 블록 렌더러)
│   ├── table.rs                     (Table 블록 렌더러)
│   ├── list.rs                      (List 블록 렌더러)
│   ├── code.rs                      (CodeBlock 블록 렌더러)
│   ├── quote.rs                     (BlockQuote 블록 렌더러)
│   └── misc.rs                      (HorizontalRule + Footnote 블록 렌더러)
├── ui_renderer.rs                   (UIRenderer 진입점 + 공유 유틸리티)
├── ast.rs
├── lexer.rs
├── token_parser.rs
└── renderer.rs
```

## 모듈별 책임

### `parser/ui/mod.rs`
```rust
pub mod heading;
pub mod table;
pub mod list;
pub mod code;
pub mod quote;
pub mod misc;

pub use heading::render_heading_block;
pub use heading::render_paragraph_block;
pub use table::render_table_block;
pub use list::render_list_block;
pub use code::render_code_block;
pub use quote::render_quote_block;
pub use misc::render_hr_block;
pub use misc::render_footnote_block;
```

### `parser/ui/heading.rs`
- `pub fn render_heading_block(block: &Block, raw: impl Fn(usize) -> String, count: usize) -> Vec<ProcessedLine>`
- `pub fn render_paragraph_block(block: &Block, raw: impl Fn(usize) -> String, count: usize) -> Vec<ProcessedLine>`
- `pub fn heading_raw_line_count(block: &Block) -> usize`
- `pub fn paragraph_raw_line_count(block: &Block) -> usize`
- **소스:** `block_to_lines_with_raw()`의 Heading/Paragraph 핸들러 + `block_to_lines()`의 동일 핸들러

### `parser/ui/table.rs`
- `pub fn render_table_block(block: &Block, raw: impl Fn(usize) -> String, count: usize) -> Vec<ProcessedLine>`
- `pub fn table_raw_line_count(block: &Block) -> usize`
- `pub fn collect_cell_spans(cell: &TableCell) -> CellData` (이전 L938)
- **소스:** `block_to_lines_with_raw()`의 Table 핸들러 + `block_to_lines()`의 동일 핸들러

### `parser/ui/list.rs`
- `pub fn render_list_block(block: &Block, raw: impl Fn(usize) -> String, count: usize) -> Vec<ProcessedLine>`
- `pub fn list_raw_line_count(block: &Block) -> usize`
- `pub fn collect_list_item_text(item: &ListItem) -> String` (이전 L923)
- **소스:** `block_to_lines_with_raw()`의 List 핸들러 + `block_to_lines()`의 동일 핸들러

### `parser/ui/code.rs`
- `pub fn render_code_block(block: &Block, raw: impl Fn(usize) -> String, count: usize) -> Vec<ProcessedLine>`
- `pub fn code_raw_line_count(block: &Block) -> usize`
- **소스:** `block_to_lines_with_raw()`의 CodeBlock 핸들러 + `block_to_lines()`의 동일 핸들러

### `parser/ui/quote.rs`
- `pub fn render_quote_block(block: &Block, raw: impl Fn(usize) -> String, count: usize) -> Vec<ProcessedLine>`
- `pub fn quote_raw_line_count(block: &Block) -> usize`
- **소스:** `block_to_lines_with_raw()`의 BlockQuote 핸들러 + `block_to_lines()`의 동일 핸들러
- BlockQuote는 children 재귀 처리를 위해 다른 블록 모듈의 함수들을 호출해야 함.
  이 순환 참조 문제를 해결하기 위해 `parser/ui/mod.rs`에서 `render_block_dispatch()` 함수 제공

### `parser/ui/misc.rs`
- `pub fn render_hr_block(block: &Block, raw: impl Fn(usize) -> String, count: usize) -> Vec<ProcessedLine>`
- `pub fn render_footnote_block(block: &Block, raw: impl Fn(usize) -> String, count: usize) -> Vec<ProcessedLine>`
- `pub fn hr_raw_line_count(block: &Block) -> usize`
- `pub fn footnote_raw_line_count(block: &Block) -> usize`
- **소스:** `block_to_lines_with_raw()`의 HR/Footnote 핸들러 + `block_to_lines()`의 동일 핸들러

### `parser/ui_renderer.rs` (리팩토링 후 ~200라인)
- `UIRenderer` 구조체 (그대로 유지)
- `impl UIRenderer { render_with_raw_lines() }` (그대로 유지)
- `impl Renderer for UIRenderer { render() }` (그대로 유지)
- `block_raw_line_count()` → dispatch 함수로 변경 (각 모듈의 count 함수 호출)
- `block_to_lines_with_raw()` → dispatch 함수로 변경 (각 모듈의 render 함수 호출)
- `block_to_lines()` → dispatch 함수로 변경
- `empty_processed_line()` (그대로 유지)
- `split_inline_by_lines()` (그대로 유지)
- `inline_spans_to_span_data()` (그대로 유지)
- `color_val_to_string()` (그대로 유지)
- `build_rich_text()` / `build_clean_text()` (그대로 유지)
- **테스트 코드는 유지하거나 `parser/ui/tests.rs`로 분리 고려**

## 블록 디스패치 로직

```rust
// ui_renderer.rs — dispatch 함수
fn block_raw_line_count(block: &Block) -> usize {
    match &block.kind {
        BlockType::Heading { .. } => ui::heading::heading_raw_line_count(block),
        BlockType::Paragraph { .. } => ui::heading::paragraph_raw_line_count(block),
        BlockType::CodeBlock { .. } => ui::code::code_raw_line_count(block),
        BlockType::BlockQuote { .. } => ui::quote::quote_raw_line_count(block),
        BlockType::List { .. } => ui::list::list_raw_line_count(block),
        BlockType::Table { .. } => ui::table::table_raw_line_count(block),
        BlockType::HorizontalRule => ui::misc::hr_raw_line_count(block),
        BlockType::Footnote { .. } => ui::misc::footnote_raw_line_count(block),
    }
}

fn block_to_lines_with_raw(block: &Block, raw_lines: &[String], raw_idx: usize, count: usize) -> Vec<ProcessedLine> {
    let raw = |offset: usize| -> String {
        raw_lines.get(raw_idx + offset).cloned().unwrap_or_default()
    };
    match &block.kind {
        BlockType::Heading { .. } => ui::heading::render_heading_block(block, raw, count),
        BlockType::Paragraph { .. } => ui::heading::render_paragraph_block(block, raw, count),
        BlockType::CodeBlock { .. } => ui::code::render_code_block(block, raw, count),
        BlockType::BlockQuote { .. } => ui::quote::render_quote_block(block, raw, count),
        BlockType::List { .. } => ui::list::render_list_block(block, raw, count),
        BlockType::Table { .. } => ui::table::render_table_block(block, raw, count),
        BlockType::HorizontalRule => ui::misc::render_hr_block(block, raw, count),
        BlockType::Footnote { .. } => ui::misc::render_footnote_block(block, raw, count),
    }
}
```

## BlockQuote 순환 참조 해결

`quote.rs`가 children 블록을 렌더링하려면 다른 모듈의 함수가 필요함.
이를 위해 `parser/ui/mod.rs`에 `render_block_dispatch()` 함수 제공:

```rust
// parser/ui/mod.rs
pub fn render_block_dispatch(
    block: &Block,
    raw: &dyn Fn(usize) -> String,
    count: usize,
) -> Vec<ProcessedLine> {
    match &block.kind {
        BlockType::Heading { .. } => heading::render_heading_block(block, raw, count),
        // ... 모든 타입 dispatch
    }
}
```

BlockQuote 렌더러가 이 함수를 호출하여 children 처리.

## `block_to_lines()` (AST-only, no raw) 처리

`block_to_lines()`는 `Renderer` 트레이트 impl에서 사용되는 AST-only 함수.
각 블록 모듈에 `*_to_lines(block, lines)` 함수를 추가하거나,
dispatch 함수가 AST-only 모드에서도 동작하도록 설계:

```rust
// parser/ui/mod.rs
pub fn block_to_lines(block: &Block, lines: &mut Vec<ProcessedLine>) {
    match &block.kind {
        BlockType::Heading { .. } => heading::heading_to_lines(block, lines),
        // ...
    }
}
```

## 테스트 전략

기존 테스트는 `ui_renderer.rs`에 남겨둠. 각 블록 모듈에도 단위 테스트 추가 가능.
테스트가 기존과 동일하게 동작하는지 `cargo test`로 검증.

## import 경로 변경 사항

- `src/parser/ui_renderer.rs` 내부:
  - `use crate::parser::ui::{heading, table, list, code, quote, misc};` — 새 dispatch
- `src/parser/token_parser.rs` 등 기존 import: **변경 없음** (ui_renderer.rs의 pub 함수 경로 동일)
- `src/editor_handlers.rs`: `use pgml_editor::parser::ui_renderer::UIRenderer` — **변경 없음** (UIRenderer는 ui_renderer.rs에 남음)

## 구현 순서

1. `parser/ui/mod.rs` 생성 (모듈 선언)
2. `parser/ui/heading.rs` 생성 + Heading/Paragraph 로직 이동
3. `parser/ui/table.rs` 생성 + Table 로직 이동
4. `parser/ui/list.rs` 생성 + List 로직 이동
5. `parser/ui/code.rs` 생성 + CodeBlock 로직 이동
6. `parser/ui/quote.rs` 생성 + BlockQuote 로직 이동
7. `parser/ui/misc.rs` 생성 + HR/Footnote 로직 이동
8. `parser/ui/mod.rs` dispatch 함수 구현
9. `ui_renderer.rs` dispatch 버전으로 축소
10. `cargo test`로 전체 테스트 통과 확인
