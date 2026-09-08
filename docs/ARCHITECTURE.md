# PGML Editor Architecture

> System Architecture Overview — AST 기반 리팩토링 (v2.0)

## Layered Architecture

```
┌─────────────────────────────────────────────┐
│                  UI Layer                    │
│     (Slint + main.rs)                       │
│                                             │
│  EditorCanvas · Toolbar · Sidebar · Status  │
└──────────────────────┬──────────────────────┘
                       │ LineData / SpanData
┌──────────────────────▼──────────────────────┐
│             Adapter Layer                    │
│     (editor_adapter.rs)                     │
│                                             │
│  ProcessedLine → LineData (Slint Model)     │
└──────────────────────┬──────────────────────┘
                       │ Vec<ProcessedLine>
┌──────────────────────▼──────────────────────┐
│           Renderer Layer                    │
│                                            │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐   │
│  │   UI     │ │  HTML    │ │ Markdown │   │
│  │ Renderer │ │ Renderer │ │ Renderer │   │
│  └──────────┘ └──────────┘ └──────────┘   │
│  ┌──────────┐                              │
│  │   PDF    │                              │
│  │ Renderer │                              │
│  └──────────┘                              │
└──────────────────────┬──────────────────────┘
                       │ Document (AST)
┌──────────────────────▼──────────────────────┐
│            Parser Layer                     │
│                                             │
│  Lexer → Token Stream → Parser → Document  │
│                                             │
│  Files: lexer.rs · token_parser.rs · ast.rs │
└──────────────────────┬──────────────────────┘
                       │ Token stream
┌──────────────────────▼──────────────────────┐
│            Lexer Layer                      │
│     (lexer.rs)                              │
│                                             │
│  Raw PGML text → Vec<Token>                 │
└─────────────────────────────────────────────┘
```

## Module Dependency Graph

```
lib.rs (public API: parse_pgml, Renderer trait)
  ├── parser/
  │   ├── mod.rs
  │   ├── lexer.rs        (Token, SpanAttr, ColorVal)
  │   ├── ast.rs           (Document, Block, BlockType, InlineSpan)
  │   ├── token_parser.rs  (Parser: Token → Document)
  │   ├── renderer.rs      (Legacy — DO NOT MODIFY)
  │   └── ui_renderer.rs   (UIRenderer: Document → Vec<ProcessedLine>)
  ├── html_renderer.rs     (HtmlRenderer: Document → String)
  ├── markdown_renderer.rs (MarkdownRenderer: Document → String)
  ├── pdf_renderer.rs      (PdfRenderer: Document → Vec<u8>)
  ├── error.rs             (ParseError, RenderError)
  └── config.rs            (Preferences, font_paths)

main.rs (binary)
  └── editor_adapter.rs    (ProcessedLine → Slint LineData Model)
```

## Data Flow

1. **Source text** (raw lines) → join with `\n`
2. **`parse_pgml()`** → Lexer tokenizes → Parser builds AST `Document`
3. **`Renderer::render(&doc)`** → Output (ProcessedLine / HTML / MD / PDF)
4. **`editor_adapter::document_to_line_model()`** (UI only) → Slint `VecModel<LineData>`

## Key Design Decisions

- **AST-first**: All renderers consume AST, not raw tokens
- **Renderer trait**: Common interface enables uniform API
- **Legacy isolation**: Original `renderer.rs` and `pdf_exporter.rs` are preserved
- **No re-exports**: Types stay in their modules to maintain encapsulation
- **Korean error messages**: End-user facing errors use Korean
- **Technical comments**: Internal docs use English
