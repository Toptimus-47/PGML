# PGML Core API Reference

> Version: 2.0 (AST 기반 리팩토링)

## Public Functions

### `parse_pgml(source: &str) -> Result<Document, ParseError>`

PGML 소스 문자열을 AST `Document`로 파싱합니다.

문서 제목은 소스 첫 줄의 `[H1]` 헤더에서 자동 추출됩니다.

```rust
use pgml_editor::parse_pgml;

let doc = parse_pgml("[H1] My Document\n\nContent")?;
assert_eq!(doc.metadata.title, "My Document");
```

### `parse_pgml_with_title(source: &str, title: &str) -> Result<Document, ParseError>`

PGML 소스를 파싱하되, 제목을 외부에서 명시적으로 지정합니다.

```rust
use pgml_editor::parse_pgml_with_title;

let doc = parse_pgml_with_title("Content", "Custom Title")?;
assert_eq!(doc.metadata.title, "Custom Title");
```

## Public Trait

### `Renderer`

AST `Document`를 출력 포맷으로 변환하는 공통 인터페이스입니다.

```rust
pub trait Renderer {
    type Output;
    fn render(&self, doc: &Document) -> Result<Self::Output, RenderError>;
}
```

#### 구현체

| 렌더러 | Output | 위치 |
|--------|--------|------|
| `UIRenderer` | `Vec<ProcessedLine>` | `parser::ui_renderer` |
| `HtmlRenderer` | `String` | `html_renderer` |
| `MarkdownRenderer` | `String` | `markdown_renderer` |
| `PdfRenderer` | `Vec<u8>` | `pdf_renderer` |

#### 사용 예

```rust
use pgml_editor::{parse_pgml, Renderer};
use pgml_editor::html_renderer::HtmlRenderer;

let doc = parse_pgml("[H1] Hello")?;
let renderer = HtmlRenderer;
let html: String = renderer.render(&doc)?;
```

## Key Types

### `Document` (`parser::ast::Document`)

```rust
pub struct Document {
    pub metadata: DocumentMetadata,
    pub blocks: Vec<Block>,
}
```

### `Block` / `BlockType` (`parser::ast`)

블록 타입: `Heading`, `Paragraph`, `CodeBlock`, `BlockQuote`, `List`, `Table`, `HorizontalRule`, `Footnote`

### `InlineSpan` (`parser::ast`)

인라인 텍스트 조각과 속성(`SpanAttr`) 벡터.

### `ParseError` (`error`)

파싱 단계 에러 (7 variants).

### `RenderError` (`error`)

렌더링 단계 에러 (5 variants).

## Feature Flags (예정)

추후 기능 확장 시 도입 예정:
- `pdf` — PDF 렌더러 활성화 (기본 활성)
- `html` — HTML 렌더러 활성화 (기본 활성)
