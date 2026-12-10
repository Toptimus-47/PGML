# Migration Guide: Legacy → AST-based API

> v1.x (Token-based) → v2.0 (AST-based)

## Overview

v2.0 introduces AST-based parsing and rendering. The legacy token-based API remains available but deprecated.

## What Changed

### ✅ New API (Recommended)

```rust
use pgml_editor::parse_pgml;
use pgml_editor::parser::ui_renderer::UIRenderer;
use pgml_editor::Renderer;

// Parse
let doc = parse_pgml(source)?;

// Render
let renderer = UIRenderer;
let lines = renderer.render(&doc)?;
```

### ❌ Legacy API (Deprecated)

```rust
// Old way — still works but deprecated
use pgml_editor::parser::lexer::Lexer;
use pgml_editor::parser::renderer::convert_pgml_to_rich_text_by_lines;

let mut lexer = Lexer::new(source);
let tokens = lexer.tokenize();
let lines = convert_pgml_to_rich_text_by_lines(&tokens);
```

## Migration Steps

### Step 1: Replace Lexer + convert_pgml_to_rich_text_by_lines

**Before:**
```rust
let mut lexer = Lexer::new(&full_text);
let tokens = lexer.tokenize();
let rich_lines = convert_pgml_to_rich_text_by_lines(&tokens);
```

**After:**
```rust
let doc = parse_pgml(&full_text)?;
let renderer = UIRenderer;
let rich_lines = renderer.render(&doc)?;
```

### Step 2: Replace PDF Export

**Before:**
```rust
use pgml_editor::pdf_exporter::export_to_pdf;
export_to_pdf(&lines, "output.pdf")?;
```

**After:**
```rust
use pgml_editor::pdf_renderer::PdfRenderer;
use pgml_editor::Renderer;

let doc = parse_pgml(source)?;
let pdf_bytes = PdfRenderer.render(&doc)?;
std::fs::write("output.pdf", pdf_bytes)?;
```

### Step 3: Update Imports

Remove:
- `pgml_editor::parser::lexer::Lexer`
- `pgml_editor::parser::renderer::convert_pgml_to_rich_text_by_lines`

Add:
- `pgml_editor::parse_pgml`
- `pgml_editor::Renderer`
- Appropriate renderer (`UIRenderer`, `HtmlRenderer`, etc.)

## Legacy Code Status

| Function | Status | Replacement |
|----------|--------|-------------|
| `Lexer::new()` + `tokenize()` | Deprecated | Use `parse_pgml()` |
| `convert_pgml_to_rich_text_by_lines()` | Deprecated | Use `UIRenderer` |
| `export_to_pdf()` | Deprecated | Use `PdfRenderer` |
| `renderer.rs` (entire file) | Frozen — DO NOT MODIFY | N/A |
| `pdf_exporter.rs` (entire file) | Frozen — DO NOT MODIFY | N/A |

## Rendering Equivalents

| Output | Legacy | New |
|--------|--------|-----|
| UI Lines | `convert_pgml_to_rich_text_by_lines()` | `UIRenderer` |
| HTML | — | `HtmlRenderer` |
| Markdown | — | `MarkdownRenderer` |
| PDF | `export_to_pdf()` | `PdfRenderer` |

## SpanData v2.1 — `flags` 단일 비트필드 (ADR-003)

ADR-003 확정(`F1=A F2=B F3=A F4=A F5=A F6=A F7=A`)에 따라 `SpanData` 의 서식 5개 bool 필드가
`FormatFlags(u8)` 하나로 통합되었다. **PGML 문법은 변하지 않는다** — 태그(`[B]`/`[I]`/`[U]`/`[CL]`/`[HL]`)와
파싱 결과 AST 는 동일하며, 바뀐 것은 **렌더러/뷰모델의 표현**뿐이다.

### 필드 전환표

| v2.0 (이전) | v2.1 (이후) | 비고 |
|---|---|---|
| `bold: bool` | `flags.contains(FormatFlags::BOLD)` | `F1` bit0 |
| `italic: bool` | `flags.contains(FormatFlags::ITALIC)` | `F1` bit1 |
| `underline: bool` | `flags.contains(FormatFlags::UNDERLINE)` | `F1` bit2 |
| `strikethrough: bool` | `flags.contains(FormatFlags::STRIKETHROUGH)` | `F1` bit3 |
| `highlight: bool` | `flags.contains(FormatFlags::HIGHLIGHT)` | `F1` bit4 |
| `has_color: bool` / `color: String` | **변경 없음** | 비트가 아님 |
| `footnote: Option<u32>` | **변경 없음** | 비트가 아님 |
| — | `FormatFlags::OBLIQUE` | 예약(미사용, `F5`) |

### 코드 전환 예

```rust
// before
if span.italic { render_italic(span.text) }
SpanData { text, bold: true, italic: true, ..Default::default() }

// after
use pgml::span::FormatFlags;
if span.flags.contains(FormatFlags::ITALIC) { render_italic(span.text) }
SpanData {
    text,
    flags: FormatFlags::BOLD | FormatFlags::ITALIC,
    has_color: false,
    color: String::new(),
    footnote: None,
}
```

### 직렬화 정책 (`F3=A`)

- **쓰기:** 항상 신 포맷 — `{"text":"…","flags":3,"has_color":false,"color":"","footnote":null}`
- **읽기:** `flags` 가 있으면 그 값이 정본, 없으면 구 키(`bold`/`italic`/`underline`/`strikethrough`/`highlight`)를 OR 조립, 둘 다 없으면 `EMPTY`
- 구 JSON 지원은 **읽기 전용**이며, 구 포맷으로 다시 쓰지 않는다.

### 표면(Slint) 전달

```
pgml::span::SpanData.flags.bits()  →  Slint SpanData.flags (int)  →  FormatFlags.has(flags, FormatFlags.italic)
```

- Slint 비트 값 정본은 `export global FormatFlags`(types.slint) 이며, 표면에서 숫자 리터럴 마스킹은 금지된다.
- **Slint 에는 비트 AND(`&`) 연산자가 없다** — 판정은 전역 `pure public function has(flags, bit)` 를 경유한다
  (`flags mod (2·bit) >= bit`). `&` 표기나 `flags % 4` 같은 리터럴 비교는 소스 스캔 테스트에서 실패한다.
- `FormatFlags` 는 `pgml` 루트로 재공개하지 않는다 — 경로는 `pgml::span::FormatFlags`.

### 폐기 정책 (`F6=A`)

이전 bool 필드와 그 접근자는 **병행 제공하지 않고 전면 제거**되었다. 두 표현의 공존은 SSOT 위반이며,
누락된 소비처는 컴파일 에러로 검출된다. 이 저장소 외부 소비자는 존재하지 않는다.

## Testing

Legacy tests continue to pass. New integration tests cover the full AST pipeline:

```bash
cargo test --lib        # Unit tests (77+)
cargo test --test integration_test  # Integration tests
```
