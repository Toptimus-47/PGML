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

## Testing

Legacy tests continue to pass. New integration tests cover the full AST pipeline:

```bash
cargo test --lib        # Unit tests (77+)
cargo test --test integration_test  # Integration tests
```
