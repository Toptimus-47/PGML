# PGML 크레이트 분리 아키텍처 검토

> 작성일: 2025-01-XX
> 목적: `pgml_editor` 모노크레이트에서 순수 파서 라이브러리 `pgml` 크레이트 분리 설계

---

## 1. 현재 의존성 분석

### 1.1 현재 단일 크레이트 내 파일 간 의존성 그래프

```
┌─────────────────────────────────────────────────────────┐
│  pgml_editor (단일 Cargo workspace)                      │
│                                                          │
│  src/lib.rs                                              │
│   ├── pub trait Renderer { type Output; fn render(); }   │
│   ├── pub fn parse_pgml()                                │
│   └── pub fn parse_pgml_with_title()                     │
│                                                          │
│  src/parser/ ──── (파서 코어 + UI 렌더러 혼재) ──────     │
│   ├── lexer/mod.rs                                       │
│   │   └── Token, SpanAttr, ColorVal (serde)              │
│   ├── ast.rs  ←── lexer::SpanAttr                        │
│   │   └── Document, Block, BlockType, InlineSpan         │
│   ├── token_parser/  ←── ast, lexer::Token               │
│   │   └── Parser: Token → Document                       │
│   ├── span.rs  ←── serde (only)                          │
│   │   └── [★] SpanData, CellData, ProcessedLine          │
│   ├── renderer.rs  ←── span, legacy_renderer (re-export) │
│   ├── legacy_renderer.rs  ←── lexer, span                │
│   ├── ui_renderer.rs  ←── ast, lexer, span, ui/, Renderer│
│   │   └── UIRenderer (impl Renderer for Vec<ProcessedLine>)│
│   └── ui/  ←── ast, span::ProcessedLine                  │
│       ├── heading.rs, table.rs, list.rs, code.rs         │
│       └── quote.rs, misc.rs                              │
│                                                          │
│  src/error.rs  ←── ast::SourceSpan                       │
│   └── ParseError, RenderError                            │
│                                                          │
│  src/html_renderer.rs  ←── ast, lexer, span, Renderer    │
│  src/markdown_renderer.rs  ←── ast, lexer, Renderer       │
│  src/pdf_renderer.rs  ←── ast, config, Renderer, printpdf │
│  src/config.rs  ←── serde, fs                            │
│                                                          │
│  src/editor_adapter.rs  ←── slint, span::ProcessedLine   │
│  src/handlers/  ←── slint, parse_pgml, UIRenderer, config│
│  src/main.rs  ←── slint, editor_adapter, handlers        │
└─────────────────────────────────────────────────────────┘
```

### 1.2 외부 의존성 분류

| 의존성 | 사용 위치 | 비고 |
|--------|-----------|------|
| `slint` (+ skia) | `main.rs`, `editor_adapter.rs`, `handlers/` | UI 전용 |
| `bumpalo` | — | 현재 미사용 가능성 |
| `printpdf` | `pdf_renderer.rs` | 포맷 렌더러 전용 |
| `rfd` | `handlers/file.rs` | 파일 다이얼로그 |
| `tokio` | `main.rs` | 비동기 런타임 |
| `serde` / `serde_json` | `ast.rs`, `span.rs`, `lexer.rs`, `config.rs` | 직렬화 |
| `chrono` | `ast.rs` | 타임스탬프 |
| `thiserror` | `error.rs` | 에러 파생 |

**순수 파서 코어의 최소 의존성** = `serde` + `chrono` + `thiserror` (Slint/UI 의존성 제로)

---

## 2. 경계 식별: `pgml` 코어 vs `pgml_editor`

### 2.1 `pgml` 크레이트로 이동할 파일

| 파일 | 이유 | 처리 방식 |
|------|------|-----------|
| `src/parser/lexer/` | 순수 토크나이저, UI 의존성 없음 | 그대로 이동 |
| `src/parser/ast.rs` | AST 타입 정의, lexer::SpanAttr만 참조 | 그대로 이동 |
| `src/parser/token_parser/` | Token → Document 변환, pure logic | 그대로 이동 |
| `src/parser/span.rs` | SpanData, CellData, escape_html, is_valid_html_color 유지 | **SpanData/CellData만 이동, ProcessedLine 제거** |
| `src/parser/renderer.rs` | re-export 허브 | 재구성하여 이동 |
| `src/parser/legacy_renderer.rs` | 레거시 호환, ProcessedLine 의존 문제 있음 | **하단 §4 참고** |
| `src/error.rs` | ParseError + RenderError | 그대로 이동 |
| `src/lib.rs`의 `Renderer` trait | trait 자체는 UI 독립적 | `pgml`의 `lib.rs`로 이동 |
| `src/lib.rs`의 `parse_pgml()`, `parse_pgml_with_title()` | 순수 파싱 함수 | `pgml`의 `lib.rs`로 이동 |

### 2.2 `pgml_editor`에 남을 파일

| 파일 | 이유 |
|------|------|
| `src/main.rs` | Slint 애플리케이션 진입점 |
| `src/editor_adapter.rs` | ProcessedLine → Slint LineData 변환 (Slint 의존) |
| `src/editor_handlers.rs` | re-export |
| `src/handlers/` | UI 콜백 (Slint 의존) |
| `src/config.rs` | 설정 파일 I/O (fs 의존) |
| `src/pdf_exporter.rs` | PDF 내보내기 다이얼로그 |
| `src/table_editor.rs` | 테이블 편집 (UI 로직) |
| `src/table_handler.rs` | 테이블 핸들러 (UI 로직) |
| `src/parser/ui/` | **모듈 전체 이동** — UI 전용 ProcessedLine 생성 |
| `src/parser/ui_renderer.rs` | UIRenderer — Slint 의존은 없지만 UI 레이어 |

### 2.3 논의가 필요한 파일

| 파일 | 쟁점 | 판단 |
|------|------|------|
| `src/parser/span.rs`의 `ProcessedLine` | UI 플래그를 가진 flat 구조체 | **`pgml_editor`로 이동** |
| `src/html_renderer.rs` | Slint 미의존 but pgml의 Renderer 구현체 | `pgml_editor` 유지 (포맷 렌더러는 에디터 레이어) |
| `src/markdown_renderer.rs` | 동일 | `pgml_editor` 유지 |
| `src/pdf_renderer.rs` | printpdf + config 의존 | `pgml_editor` 유지 |
| `src/parser/legacy_renderer.rs` | ProcessedLine 생성, but 레거시 호환 | `pgml_editor` 이동 (ProcessedLine 의존 때문) |

---

## 3. 인터페이스 설계: `pgml` 공개 API

### 3.1 최종 API 표면

```rust
// ===== pgml crate =====

/// 파싱
pub fn parse_pgml(source: &str) -> Result<Document, ParseError>;
pub fn parse_pgml_with_title(source: &str, title: &str) -> Result<Document, ParseError>;

/// AST 타입
pub mod ast {
    pub struct Document { pub metadata, pub blocks }
    pub struct Block { pub id, pub span, pub kind: BlockType }
    pub enum BlockType { Heading, Paragraph, CodeBlock, BlockQuote, List, Table, HorizontalRule, Footnote }
    pub struct InlineSpan { pub id, pub span, pub text, pub attrs }
    pub struct NodeId(u64);
    pub struct SourceSpan { pub start_line, start_col, pub end_line, pub end_col }
    pub struct ListItem { pub id, pub span, pub children }
    pub struct TableRow { pub id, pub cells }
    pub struct TableCell { pub id, pub span, pub inline }
}

/// 렉서 타입 (재사용 필요 시 공개)
pub mod lexer {
    pub enum Token { ... }
    pub enum SpanAttr { Bold, Italic, Underline, Strikethrough, Highlight, Color(ColorVal), ... }
    pub enum ColorVal { Named(String), Hex(String), Rgb(u8,u8,u8), Cmyk(u8,u8,u8,u8) }
}

/// 공유 데이터 구조체
pub mod span {
    pub struct SpanData { pub text, pub bold, pub italic, pub underline, pub strikethrough, pub has_color, pub color }
    pub struct CellData { pub text, pub spans }
    pub fn escape_html(s: &str, in_code: bool) -> String;
    pub fn is_valid_html_color(c: &str) -> bool;
}

/// Renderer 트레이트
pub trait Renderer {
    type Output;
    fn render(&self, doc: &Document) -> Result<Self::Output, RenderError>;
}

/// 에러 타입
pub enum ParseError { ... }
pub enum RenderError { ... }
```

### 3.2 `pgml` Cargo.toml

```toml
[package]
name = "pgml"
version = "0.1.0"
edition = "2024"
license = "GPL-3.0-or-later"

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
chrono = { version = "0.4", features = ["serde"] }
thiserror = "2"

[dev-dependencies]
mockall = "0.13"
rstest = "0.24"
```

### 3.3 `pgml_editor` Cargo.toml

```toml
[package]
name = "pgml_editor"
version = "0.1.0"
edition = "2024"
license = "GPL-3.0-or-later"

[dependencies]
pgml = { path = "../pgml" }       # ← 핵심: 로컬 의존성
bumpalo = "3.20.3"
printpdf = "0.10.0"
rfd = "0.17.2"
slint = { version = "1.17.1", features = ["renderer-skia"] }
tokio = { version = "1.52.3", features = ["rt-multi-thread", "macros"] }
serde = { version = "1.0.228", features = ["derive"] }
serde_json = "1.0.150"
chrono = { version = "0.4.39", features = ["serde"] }
thiserror = "2.0.18"

[build-dependencies]
slint-build = "1.17.1"

[dev-dependencies]
mockall = "0.13.1"
rstest = "0.24.0"
```

---

## 4. `ProcessedLine`, `SpanData`, `CellData` 분리 전략

### 4.1 현재 상황

모두 `src/parser/span.rs`에 공존:

```rust
// parser/span.rs (현재)
pub struct SpanData { ... }       // ✅ 순수 데이터, UI 무관
pub struct CellData { ... }       // ✅ 순수 데이터, UI 무관
pub struct ProcessedLine { ... }  // ❌ UI 전용 필드 다수 포함
pub fn escape_html(...);          // ✅ 유틸리티
pub fn is_valid_html_color(...);  // ✅ 유틸리티
```

### 4.2 분리 방안

**`pgml`에 남길 것 (`span.rs` → `pgml/src/span.rs`)**
```rust
pub struct SpanData {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub has_color: bool,
    pub color: String,
}

pub struct CellData {
    pub text: String,
    pub spans: Vec<SpanData>,
}

pub fn escape_html(s: &str, in_code: bool) -> String;
pub fn is_valid_html_color(c: &str) -> bool;
```

**`pgml_editor`로 이동할 것 (`process_line.rs` → `pgml_editor/src/process_line.rs`)**
```rust
pub struct ProcessedLine {
    pub rich_text: String,
    pub clean_text: String,
    pub spans: Vec<pgml::span::SpanData>,  // pgml의 SpanData 참조
    pub header_level: i32,
    pub is_special: bool,
    pub is_comment: bool,
    pub is_table_content: bool,
    pub is_table_start: bool,
    pub is_code_block: bool,
    pub is_code_start: bool,
    pub is_code_content: bool,
    pub is_hr: bool,
    pub table_title: String,
    pub table_rows: Vec<Vec<pgml::span::CellData>>,  // pgml의 CellData 참조
    pub code_content: String,
    pub is_unordered_list: bool,
    pub is_ordered_list: bool,
    pub ordered_list_index: i32,
    pub is_blockquote: bool,
}
```

### 4.3 `legacy_renderer.rs` 처리

`legacy_renderer.rs`는 `ProcessedLine`을 생성하므로 `pgml_editor`로 이동해야 함.
단, `pgml::lexer`와 `pgml::span`(SpanData, CellData, escape_html, is_valid_html_color)에 의존.

```rust
// pgml_editor/src/legacy_renderer.rs
use pgml::lexer::{Token, SpanAttr, ColorVal};
use pgml::span::{SpanData, CellData, escape_html, is_valid_html_color};
use crate::process_line::ProcessedLine;
```

---

## 5. Cargo Workspace 레이아웃

### 5.1 최종 디렉토리 구조

```
PGML_Editor/
├── Cargo.toml                  # [workspace] members = ["pgml", "pgml_editor"]
├── pgml/
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs              # parse_pgml(), parse_pgml_with_title(), Renderer trait
│       ├── error.rs            # ParseError, RenderError
│       ├── ast.rs              # Document, Block, BlockType, InlineSpan...
│       ├── lexer.rs            # Token, SpanAttr, ColorVal, Lexer
│       ├── parser.rs           # Parser (token_parser 통합)
│       ├── span.rs             # SpanData, CellData, escape_html, is_valid_html_color
│       └── renderer.rs         # re-export hub
│
├── pgml_editor/
│   ├── Cargo.toml              # depends on pgml, slint
│   ├── build.rs
│   ├── src/
│   │   ├── main.rs
│   │   ├── lib.rs              # (optional) 통합 테스트용 re-export
│   │   ├── config.rs
│   │   ├── process_line.rs     # ProcessedLine (← parser/span.rs에서 분리)
│   │   ├── editor_adapter.rs
│   │   ├── editor_handlers.rs
│   │   ├── html_renderer.rs
│   │   ├── markdown_renderer.rs
│   │   ├── pdf_renderer.rs
│   │   ├── pdf_exporter.rs
│   │   ├── table_editor.rs
│   │   ├── table_handler.rs
│   │   ├── ui_renderer.rs      # UIRenderer (← parser/ui_renderer.rs)
│   │   ├── ui/                 # (← parser/ui/ 그대로)
│   │   │   ├── mod.rs
│   │   │   ├── heading.rs
│   │   │   ├── table.rs
│   │   │   ├── list.rs
│   │   │   ├── code.rs
│   │   │   ├── quote.rs
│   │   │   └── misc.rs
│   │   ├── handlers/
│   │   │   ├── mod.rs
│   │   │   ├── edit.rs
│   │   │   ├── file.rs
│   │   │   └── table.rs
│   │   └── legacy_renderer.rs  # (← parser/legacy_renderer.rs)
│   ├── ui/                     # Slint .slint files
│   └── tests/
│
├── tests/                      # 통합 테스트
│   ├── integration_test.rs
│   ├── mock_parser.rs
│   └── fixtures/
│
├── ui/                         # (원본, pgml_editor/ui/로 이동 필요)
└── docs/
```

### 5.2 Workspace `Cargo.toml`

```toml
[workspace]
resolver = "2"
members = [
    "pgml",
    "pgml_editor",
]

[workspace.package]
version = "0.1.0"
edition = "2024"
license = "GPL-3.0-or-later"
```

---

## 6. 단계별 마이그레이션 전략

### Phase 0: 사전 준비 (브랜치 + 검증)

1. Git 브랜치 생성: `chore/pgml-crate-separation`
2. 현재 `main` 브랜치에서 `cargo test` 전구간 통과 확인
3. 현재 `main` 브랜치에서 `cargo build` 정상 동작 확인

### Phase 1: `pgml` 크레이트 생성 (순수 파서 코어)

**작업 목록:**

1. **workspace `Cargo.toml` 설정** — 루트에 `[workspace]` 추가
2. **`pgml/` 디렉토리 생성 + `Cargo.toml`**
3. **코어 파일 복사**
   - `src/parser/lexer/` → `pgml/src/lexer/`
   - `src/parser/ast.rs` → `pgml/src/ast.rs`
   - `src/parser/token_parser/` → `pgml/src/parser.rs` (단일 파일로 통합 또는 모듈 유지)
   - `src/parser/span.rs` → `pgml/src/span.rs` (**ProcessedLine 제거**)
   - `src/parser/renderer.rs` → `pgml/src/renderer.rs` (re-export 재구성)
   - `src/error.rs` → `pgml/src/error.rs`
4. **`pgml/src/lib.rs` 작성**
   - `pub mod` 선언 (ast, lexer, parser, span, error, renderer)
   - `Renderer` trait 정의
   - `parse_pgml()`, `parse_pgml_with_title()` 함수
5. **의존성 최소화 확인** — Slint, printpdf, rfd, tokio, bumpalo 등 제거
6. **`cargo build` + `cargo test`** (`pgml/` 디렉토리 내에서)

### Phase 2: `pgml` 크레이트 검증

1. 간단한 CLI 바이너리 또는 테스트로 `pgml::parse_pgml()` 정상 동작 확인
2. `Renderer` trait 구현체 없이 trait만 정의되었는지 확인
3. `pgml` 크레이트 단독 빌드 확인 (Slint 없이)

### Phase 3: `pgml_editor` 크레이트 재구성

**작업 목록:**

1. **`pgml_editor/Cargo.toml` 생성** — 기존 `Cargo.toml`에서 `[package]` 정보 계승
2. **기존 `src/`를 `pgml_editor/src/`로 이동**
3. **의존성 변경**
   - `use pgml_editor::parser::...` → `use pgml::...`
   - `use crate::parser::ast::...` → `use pgml::ast::...`
   - `use crate::parser::lexer::...` → `use pgml::lexer::...`
   - `use crate::parser::span::{...}` → `use pgml::span::{...}` (ProcessedLine 제외)
   - `use crate::parser::renderer::...` → `use pgml::renderer::...`
   - `use crate::error::{...}` → `use pgml::error::{...}`
   - `use crate::Renderer` → `use pgml::Renderer`
4. **`ProcessedLine` 분리**
   - `pgml_editor/src/process_line.rs` 생성
   - `SpanData` 참조를 `pgml::span::SpanData`로 변경
   - `CellData` 참조를 `pgml::span::CellData`로 변경
5. **`UIRenderer` 내 import 변경**
   - `crate::parser::ui::block_to_lines` → `crate::ui::block_to_lines`
   - `crate::parser::ast` → `pgml::ast`
   - `crate::error::RenderError` → `pgml::error::RenderError`
   - `crate::Renderer` → `pgml::Renderer`
6. **`parser/ui/` → `pgml_editor/src/ui/` 로 경로 변경**
7. **`editor_adapter.rs` import 변경**
   - `pgml_editor::parser::renderer::ProcessedLine` → `crate::process_line::ProcessedLine`

### Phase 4: 통합 테스트

1. **`pgml_editor/Cargo.toml`** 에 `pgml = { path = "../pgml" }` 추가
2. 루트 `Cargo.toml`에 workspace 멤버 등록
3. `cargo build --workspace` 전체 빌드 확인
4. `cargo test --workspace` 전체 테스트 통과 확인
5. 바이너리 실행하여 UI 정상 동작 확인

### Phase 5: 정리 및 문서화

1. 불필요해진 `src/parser/` 디렉토리 내 잔여 파일 정리
2. `src/lib.rs`에서 `pgml_editor` 전용 re-export만 남기기
3. `docs/ARCHITECTURE.md` 업데이트
4. `README.md`에 크레이트 구조 설명 추가

---

## 7. Mermaid: 크레이트 의존성 다이어그램

```mermaid
graph TB
    subgraph "pgml crate (Pure Parser)"
        PGML_LIB[lib.rs<br/>parse_pgml, Renderer trait]
        AST[ast.rs]
        LEXER[lexer.rs]
        PARSER[parser.rs]
        SPAN[span.rs<br/>SpanData, CellData]
        ERROR[error.rs<br/>ParseError, RenderError]
        RENDERER[renderer.rs<br/>re-export]

        PGML_LIB --> AST
        PGML_LIB --> PARSER
        PGML_LIB --> ERROR
        PGML_LIB --> RENDERER
        PGML_LIB --> SPAN
        PARSER --> AST
        PARSER --> LEXER
        PARSER --> ERROR
        AST --> LEXER
        RENDERER --> SPAN
    end

    subgraph "pgml_editor crate (Slint UI)"
        EDITOR_LIB[lib.rs]
        MAIN[main.rs]
        UI_RENDERER[ui_renderer.rs<br/>UIRenderer]
        UI_MOD[ui/ heading, table, list...]
        PROC_LINE[process_line.rs<br/>ProcessedLine]
        EDITOR_ADAPTER[editor_adapter.rs]
        HANDLERS[handlers/]
        HTML_RENDERER[html_renderer.rs]
        MD_RENDERER[markdown_renderer.rs]
        PDF_RENDERER[pdf_renderer.rs]
        CONFIG[config.rs]

        UI_RENDERER --> UI_MOD
        UI_RENDERER --> PROC_LINE
        UI_MOD --> PROC_LINE
        EDITOR_ADAPTER --> PROC_LINE
        HANDLERS --> UI_RENDERER
        HANDLERS --> EDITOR_ADAPTER
        MAIN --> HANDLERS
        MAIN --> EDITOR_ADAPTER

        %% pgml 의존성
        UI_RENDERER -.->|use pgml| PGML_LIB
        UI_MOD -.->|use pgml| SPAN
        PROC_LINE -.->|use pgml| SPAN
        HANDLERS -.->|use pgml| PGML_LIB
        HTML_RENDERER -.->|use pgml| PGML_LIB
        MD_RENDERER -.->|use pgml| PGML_LIB
        PDF_RENDERER -.->|use pgml| PGML_LIB
        ERROR -.->|use pgml| ERROR
    end

    subgraph "External Dependencies"
        SLINT[slint + skia]
        PRINT_PDF[printpdf]
        RFD[rfd]
        TOKIO[tokio]

        SLINT --- MAIN
        SLINT --- EDITOR_ADAPTER
        SLINT --- HANDLERS
        PRINT_PDF --- PDF_RENDERER
        RFD --- HANDLERS
        TOKIO --- MAIN
    end
```

---

## 8. 마이그레이션 체크리스트

### Phase 1: pgml 크레이트 생성
- [ ] 루트 `Cargo.toml`에 `[workspace]` 추가
- [ ] `pgml/Cargo.toml` 생성 (serde, chrono, thiserror만 의존)
- [ ] `pgml/src/lib.rs` 작성
- [ ] `pgml/src/ast.rs` (from `src/parser/ast.rs`)
- [ ] `pgml/src/lexer/` (from `src/parser/lexer/`)
- [ ] `pgml/src/parser/` (from `src/parser/token_parser/`)
- [ ] `pgml/src/span.rs` (from `src/parser/span.rs` → **ProcessedLine 제거**)
- [ ] `pgml/src/error.rs` (from `src/error.rs`)
- [ ] `pgml/src/renderer.rs` (from `src/parser/renderer.rs` → re-export 재구성)
- [ ] `pgml` 단독 `cargo build` + `cargo test` 통과

### Phase 2: pgml_editor 재구성
- [ ] `pgml_editor/Cargo.toml` 생성 (기존 의존성 + `pgml` path 의존)
- [ ] `pgml_editor/src/process_line.rs` 생성 (ProcessedLine)
- [ ] 모든 `use crate::parser::*` → `use pgml::*` 변경
- [ ] 모든 `use crate::error::*` → `use pgml::error::*` 변경
- [ ] `UIRenderer` import 경로 조정 (`crate::ui::block_to_lines`)
- [ ] `parser/ui/` → `pgml_editor/src/ui/` 이동
- [ ] `legacy_renderer.rs` → `pgml_editor/src/` 이동 (import 조정)
- [ ] `editor_adapter.rs` import 조정 (`crate::process_line::ProcessedLine`)
- [ ] build.rs, ui/ 디렉토리 위치 확인
- [ ] `ui/` (Slint 파일) → `pgml_editor/ui/` 이동

### Phase 3: 통합 검증
- [ ] `cargo build --workspace` 성공
- [ ] `cargo test --workspace` 전체 통과
- [ ] 바이너리 실행 → UI 정상 렌더링 확인
- [ ] `pgml` 크레이트 단독 문서 생성 확인 (`cargo doc -p pgml`)

### Phase 4: 정리
- [ ] 기존 `src/` 디렉토리 내 중복/잔여 파일 제거
- [ ] `docs/ARCHITECTURE.md` 업데이트
- [ ] `docs/API.md` 업데이트 (pgml 공개 API)
- [ ] `kanban.md` 업데이트

---

## 9. 리스크 및 고려사항

### 9.1 `Parser` 타입 가시성

현재 `Parser` struct와 `parse()` 함수는 `token_parser/mod.rs`에 있고, `lib.rs`의 `parse_pgml_with_title()`에서 호출됨.
분리 후 `pgml` 크레이트에서 `Parser`를 `pub(crate)`로 유지할지, `pub`으로 공개할지 결정 필요.

**권장**: `Parser` struct는 `pub(crate)`, `parse()` 함수는 `pub` 유지.

### 9.2 `NodeId` 전역 카운터 문제

```rust
// ast.rs
static COUNTER: AtomicU64 = AtomicU64::new(0);
```

`pgml` 크레이트로 분리되면 `NodeId::new()`의 전역 카운터가 별도로 초기화됨.
이는 이전과 동일하게 동작하므로 문제 없음.

### 9.3 `SpanAttr`와 AST의 순환 참조

현재 `ast.rs`는 `lexer::SpanAttr`을 import함. 이는 `pgml` 내부에서 자연스러운 단방향 의존성임.
분리 후에도 동일하게 유지.

### 9.4 테스트 중복

`pgml` 크레이트에는 파서 단위 테스트가 포함되고,
`pgml_editor`에는 UI 관련 통합 테스트가 포함됨.
`tests/` 디렉토리의 통합 테스트는 두 크레이트를 모두 사용하는 테스트로 유지.

### 9.5 Slint 빌드 의존성

`slint-build`는 `pgml_editor/build.rs`에서만 필요.
`pgml`은 build script가 필요 없음.

---

## 10. 결론

분리 작업의 핵심은 **`ProcessedLine`이 `pgml`과 `pgml_editor` 사이의 유일한 '오염' 지점**이라는 점입니다.
이 구조체만 적절히 분리하면 나머지는 비교적 단순한 import 경로 변경 작업입니다.

**권장 분리 경계 요약:**

| 계층 | 포함 | 불포함 |
|------|------|--------|
| `pgml` | Lexer, AST, Parser, SpanData, CellData, Renderer trait, Error types | Slint, ProcessedLine, UI renderers, Config, PDF/HTML/MD renderers |
| `pgml_editor` | UIRenderer, UI block renderers, EditorAdapter, Handlers, Config, HTML/MD/PDF renderers, ProcessedLine | Lexer, AST, Parser, Renderer trait |

**`Renderer` 트레이트 판단**: `pgml`에 남음. trait 자체는 UI에 독립적이며, 모든 렌더러 구현체(UIRenderer, HtmlRenderer, MarkdownRenderer, PdfRenderer)가 이 trait을 구현함. 따라서 trait은 `pgml`에 두고, 각 구현체는 `pgml_editor`에 두는 것이 올바른 설계.
