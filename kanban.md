# PGML Refactoring Kanban Board

> 목표: 레거시 [`renderer.rs`](src/parser/renderer.rs)(토큰 기반) + [`main.rs`](src/main.rs)(파싱 내장)를 AST 기반 구조로 전환.
> 각 Task는 사전 맥락을 포함하여 Autopilot이 단독으로 완료 가능하도록 상세 기술.

---

## ✅ 검증 완료 — Phase 1: Core Infrastructure

| ID | Task | 검증 결과 |
|----|------|----------|
| pgml-arch-refactor-001 | AST 데이터 구조 | [ast.rs](src/parser/ast.rs) — Document, Block, BlockType(8 variants), InlineSpan, SourceSpan, NodeId, ListItem, TableRow, TableCell 모두 구현 완료. `cargo test --lib` 19/19 통과 ✅ |
| pgml-arch-refactor-002 | 에러 처리 타입 | [error.rs](src/error.rs) — ParseError 7 variants, RenderError 5 variants, `thiserror` 기반 한글 메시지. `cargo test --lib` 26/26 통과 ✅ |
| pgml-arch-refactor-003 | Token to AST Parser | [token_parser.rs](src/parser/token_parser.rs) — Parser 구조체, `parse()` 함수, 모든 블록 타입 파싱. `cargo test --lib` 41/41 통과 ✅ |

**Phase 1 소스 코드 상태: 완전하고 안정적이며 추가 수정 불필요.**

---

## 📋 Phase 2: API 및 렌더러 (5 Tasks)

---

### [API] 공개 API 인터페이스 정의 (`pgml-arch-refactor-004`)

**의존성:** 없음 (Phase 1만 있으면 됨)

**현재 상태:** [`src/lib.rs`](src/lib.rs)는 `pub mod` 선언만 존재. `parse_pgml()`, `parse_pgml_with_title()`, `Renderer` trait **미구현**.

**작업 내용:**
1. [`src/lib.rs`](src/lib.rs)에 다음 공개 API 추가:
   ```rust
   pub fn parse_pgml(source: &str) -> Result<Document, ParseError>
   pub fn parse_pgml_with_title(source: &str, title: &str) -> Result<Document, ParseError>
   pub trait Renderer { type Output; fn render(&self, doc: &Document) -> Result<Self::Output, RenderError>; }
   ```
2. 기존 `main.rs` import/함수 삭제 금지
3. 타입 재공개(`pub use`) 하지 않음 (캡슐화 유지)

**참고 파일:** [`src/lib.rs`](src/lib.rs), [`src/parser/ast.rs`](src/parser/ast.rs), [`src/parser/token_parser.rs`](src/parser/token_parser.rs), [`src/error.rs`](src/error.rs)

**검증:** `cargo test --lib && cargo check --lib`

---

### [RENDERER] UI 렌더러 (AST to ProcessedLine) (`pgml-renderer-ui-001`)

**의존성:** `pgml-arch-refactor-004`

**현재 상태:** [`src/parser/ui_renderer.rs`](src/parser/ui_renderer.rs) **파일 없음**. 현재 [`renderer.rs`](src/parser/renderer.rs)의 `convert_pgml_to_rich_text_by_lines()`는 토큰 기반 레거시 — **수정/삭제 금지**.

**작업 내용:**
1. [`src/parser/ui_renderer.rs`](src/parser/ui_renderer.rs) 신규 생성
2. `UIRenderer` 구조체 구현 (`Renderer` 트레이트 impl, `Output = Vec<ProcessedLine>`)
3. [`ProcessedLine`](src/parser/renderer.rs:40)/[`SpanData`](src/parser/renderer.rs:3)는 `renderer.rs`에서 `use`로 재사용
4. 블록별 변환: Heading(h1-h6), Paragraph, CodeBlock, BlockQuote, List, Table, HorizontalRule, Footnote
5. 인라인 변환: [SpanAttr](src/parser/lexer.rs:12) to SpanData (Bold/Italic/Underline/Strikethrough/Color/Highlight/FootnoteRef)
6. [`src/parser/mod.rs`](src/parser/mod.rs)에 `pub mod ui_renderer;` 추가

---

### [RENDERER] PDF 렌더러 (AST 기반) (`pgml-renderer-pdf-001`)

**의존성:** `pgml-arch-refactor-004`

**현재 상태:** [`src/pdf_renderer.rs`](src/pdf_renderer.rs) **파일 없음**. 현재 [`pdf_exporter.rs`](src/pdf_exporter.rs)는 `&[String]`(원시 라인) 입력 — **삭제 금지** (main.rs에서 계속 사용 중).

**작업 내용:**
1. [`src/pdf_renderer.rs`](src/pdf_renderer.rs) 신규 생성
2. `PdfRenderer` 구현 (`Renderer` 트레이트 impl, `Output = Vec<u8>`)
3. 블록 구조 인식, 헤더 레벨별 폰트 크기 조절, 표/코드블록 구조 인식
4. [`printpdf`](Cargo.toml:9) 크레이트 재사용
5. [`config.rs`](src/config.rs)의 `Preferences.font_paths` 활용

---

### [RENDERER] HTML 렌더러 (AST to HTML) (`pgml-renderer-html-001`)

**의존성:** `pgml-arch-refactor-004`

**현재 상태:** [`src/html_renderer.rs`](src/html_renderer.rs) **파일 없음**.

**작업 내용:**
1. [`src/html_renderer.rs`](src/html_renderer.rs) 신규 생성
2. `HtmlRenderer` 구현 (`Renderer` 트레이트 impl, `Output = String`)
3. 블록 매핑: Heading=h1~h6, Paragraph=p, CodeBlock=pre+code, BlockQuote=blockquote, List=ul/ol, Table=table, HR=hr
4. 인라인 매핑: Bold=strong, Italic=em, Underline=u, Strikethrough=s, Color=span style, Highlight=mark, FootnoteRef=sup
5. [`escape_html()`](src/parser/renderer.rs:14), [`is_valid_html_color()`](src/parser/renderer.rs:27)는 `renderer.rs`에서 import

---

### [RENDERER] Markdown 렌더러 (AST to Markdown) (`pgml-renderer-markdown-001`)

**의존성:** `pgml-arch-refactor-004`

**현재 상태:** [`src/markdown_renderer.rs`](src/markdown_renderer.rs) **파일 없음**.

**작업 내용:**
1. [`src/markdown_renderer.rs`](src/markdown_renderer.rs) 신규 생성
2. `MarkdownRenderer` 구현 (`Renderer` 트레이트 impl, `Output = String`)
3. 블록 매핑: Heading=# text, Paragraph=text, CodeBlock=```, BlockQuote=>, List=- / 1., Table=GFM pipe, HR=---, Footnote=[^label]
4. 인라인 매핑: Bold=**text**, Italic=*text*, Underline=\<u\>(HTML fallback), Strikethrough=~~text~~, FootnoteRef=[^idx]
5. 지원 불가 요소(Color/Highlight)는 `preserve_unsupported` 플래그에 따라 에러 또는 주석 처리

---

## 📋 Phase 3: 에디터 통합 (2 Tasks)

---

### [EDITOR] UI 어댑터 (Document to Slint Model) (`pgml-editor-adapter-001`)

**의존성:** `pgml-renderer-ui-001`

**현재 상태:** [`src/editor_adapter.rs`](src/editor_adapter.rs) **파일 없음**. 현재 [`main.rs`](src/main.rs)가 직접 `convert_pgml_to_rich_text_by_lines()` 호출.

**작업 내용:**
1. [`src/editor_adapter.rs`](src/editor_adapter.rs) 신규 생성
2. `UIRenderer`가 생성한 `Vec<ProcessedLine>`을 Slint [`VecModel<LineData>`](ui/editor.slint:15)로 변환하는 `document_to_line_model()` 구현
3. [`SpanData`](ui/editor.slint:5) Slint struct과 [`renderer.rs`](src/parser/renderer.rs:3)의 SpanData 연결

---

### [EDITOR] main.rs 리팩토링 (`pgml-editor-main-001`)

**의존성:** `pgml-editor-adapter-001`

**현재 상태:** [`main.rs`](src/main.rs)가 직접 `Lexer::new()` + `convert_pgml_to_rich_text_by_lines()` 호출. 파싱/렌더링 로직이 main.rs에 내장됨.

**작업 내용:**
1. [`main.rs`](src/main.rs)에서 파싱/렌더링 로직 제거
2. PGML-Core API(`parse_pgml()`, `UIRenderer`)로 대체
3. UI 콜백 핸들러(파일 제어, 라인 편집, 테이블 편집 등)는 **유지**
4. [`update_all_lines`](src/main.rs:39) 클로저 리팩토링

---

## 📋 Phase 4: 품질 보증 (3 Tasks)

---

### [TEST] 통합 테스트 (`pgml-integration-test-001`)

**의존성:** 모든 렌더러 완료 후

**현재 상태:** [`tests/integration_test.rs`](tests/integration_test.rs) **파일 없음**. 기존 [`mock_parser.rs`](tests/mock_parser.rs)는 단순 XML mockup 로드만 검증 (실제 PGML 파싱 테스트 아님).

> ⚠️ **참고:** 현재 fixture 파일들(`sample_basic.pgml`, `sample_complex.pgml`, `sample_error.pgml`)은 XML 형식(\<pgml\>, \<paragraph\>)으로, 실제 PGML 문법이 아닙니다. 통합 테스트 작성 시 **실제 PGML 구문**을 사용한 새 fixture(`sample_comprehensive.pgml`)가 필요합니다.

**작업 내용:**
1. [`tests/integration_test.rs`](tests/integration_test.rs) 신규 생성
2. 전체 파이프라인(parse to render) 검증 통합 테스트
3. 각 렌더러(UI/PDF/HTML/Markdown) 출력 정확성 검증
4. [`tests/fixtures/sample_comprehensive.pgml`](tests/fixtures/) 신규 생성 (실제 PGML 구문)

---

### [DOCS] API 문서 (`pgml-docs-api-001`)

**의존성:** `pgml-arch-refactor-004`, 모든 렌더러

**현재 상태:** `docs/` 디렉토리 **없음**.

**생성 파일:**
- [`docs/API.md`](docs/API.md) — 공개 함수/트레이트 레퍼런스
- [`docs/LANGUAGE_SPEC.md`](docs/LANGUAGE_SPEC.md) — PGML 언어 명세
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — 시스템 아키텍처 개요
- [`docs/MIGRATION_GUIDE.md`](docs/MIGRATION_GUIDE.md) — 레거시 → 신규 API 마이그레이션 가이드

---

### [MAINTENANCE] 레거시 코드 정리 (`pgml-maintenance-cleanup-001`)

**의존성:** `pgml-editor-main-001`, `pgml-integration-test-001`

**할 일:**
1. `convert_pgml_to_rich_text_by_lines`, `export_to_pdf` 등 불필요 레거시 함수 제거
2. [`Cargo.toml`](Cargo.toml) 의존성 정리 (미사용 크레이트 제거)
3. Clippy 경고 전부 해결

**검증:** `cargo clippy --all-targets` (경고 0), `cargo test` (전체 통과)

---

## 진행 상황 (pgml 분리)

| 구분 | Phase | Task | ID | 상태 |
|------|-------|------|----|------|
| 📋 | 0-PREP | 사전 준비 | pgml-sep-000 | To-Do |
| 📋 | P1-CORE | Workspace + pgml crate 초기화 | pgml-sep-001 | To-Do |
| 📋 | P1-CORE | 코어 파일 복사 (lexer, ast, parser) | pgml-sep-002 | To-Do |
| 📋 | P1-CORE | span.rs 분리 | pgml-sep-003 | To-Do |
| 📋 | P1-CORE | error.rs 복사 | pgml-sep-004 | To-Do |
| 📋 | P1-CORE | renderer.rs 재구성 | pgml-sep-005 | To-Do |
| 📋 | P1-CORE | pgml/src/lib.rs 작성 (API) | pgml-sep-006 | To-Do |
| 📋 | P1-CORE | pgml 단독 빌드 + 테스트 | pgml-sep-007 | To-Do |
| 📋 | P2-VERIFY | pgml 단독 검증 | pgml-sep-008 | To-Do |
| 📋 | P3-EDITOR | pgml_editor/Cargo.toml 생성 | pgml-sep-009 | To-Do |
| 📋 | P3-EDITOR | 소스 파일 이동 src/ → pgml_editor/src/ | pgml-sep-010 | To-Do |
| 📋 | P3-EDITOR | process_line.rs 생성 | pgml-sep-011 | To-Do |
| 📋 | P3-EDITOR | 모든 import 경로 변경 | pgml-sep-012 | To-Do |
| 📋 | P3-EDITOR | ui/ 경로 조정 | pgml-sep-013 | To-Do |
| 📋 | P3-EDITOR | build.rs/Slint 경로 조정 | pgml-sep-014 | To-Do |
| 📋 | P3-EDITOR | src/parser/ 잔여 파일 정리 | pgml-sep-015 | To-Do |
| 📋 | P4-INTEG | 전체 빌드 + 테스트 | pgml-sep-016 | To-Do |
| 📋 | P4-INTEG | pgml 단독 문서 생성 | pgml-sep-017 | To-Do |
| 📋 | P4-INTEG | 바이너리 실행 검증 | pgml-sep-018 | To-Do |
| 📋 | P5-CLEAN | ARCHITECTURE.md 업데이트 | pgml-sep-019 | To-Do |
| 📋 | P5-CLEAN | API.md 업데이트 | pgml-sep-020 | To-Do |
| 📋 | P5-CLEAN | README.md 업데이트 | pgml-sep-021 | To-Do |
| 📋 | P5-CLEAN | kanban.md 최종 업데이트 | pgml-sep-022 | To-Do |

**Progress:** 0/25 (0%) — pgml 크레이트 분리 전

## 진행 상황 (기존 리팩토링)

| 구분 | Phase | Task | ID | 상태 |
|------|-------|------|----|------|
| ✅ | Phase 1 | AST 데이터 구조 | pgml-arch-refactor-001 | **완료** |
| ✅ | Phase 1 | 에러 처리 타입 | pgml-arch-refactor-002 | **완료** |
| ✅ | Phase 1 | Token to AST Parser | pgml-arch-refactor-003 | **완료** |
| 📋 | Phase 2 | 공개 API 인터페이스 | pgml-arch-refactor-004 | To-Do (분리 후) |
| 📋 | Phase 2 | UI 렌더러 | pgml-renderer-ui-001 | To-Do (분리 후) |
| 📋 | Phase 2 | PDF 렌더러 | pgml-renderer-pdf-001 | To-Do (분리 후) |
| 📋 | Phase 2 | HTML 렌더러 | pgml-renderer-html-001 | To-Do (분리 후) |
| 📋 | Phase 2 | Markdown 렌더러 | pgml-renderer-markdown-001 | To-Do (분리 후) |
| 📋 | Phase 3 | UI 어댑터 | pgml-editor-adapter-001 | To-Do (분리 후) |
| 📋 | Phase 3 | main.rs 리팩토링 | pgml-editor-main-001 | To-Do (분리 후) |
| 📋 | Phase 4 | 통합 테스트 | pgml-integration-test-001 | To-Do (분리 후) |
| 📋 | Phase 4 | API 문서 | pgml-docs-api-001 | To-Do (분리 후) |
| 📋 | Phase 4 | 레거시 정리 | pgml-maintenance-cleanup-001 | To-Do (분리 후) |

**Progress:** 3/13 (23%) — pgml 분리 완료 후 재개

---

## 코드 검증 노트 (2026-07-16)

전체 소스 코드를 실제로 읽고 검증한 결과, kanban.md의 상태가 정확함을 확인:

| 파일 | kanban 상태 | 실제 상태 | 일치? |
|------|-----------|----------|:----:|
| [`src/parser/ast.rs`](src/parser/ast.rs) | Done ✅ | 19 tests, 완전한 AST 구조 | ✅ |
| [`src/error.rs`](src/error.rs) | Done ✅ | 26 tests, 12 variants | ✅ |
| [`src/parser/token_parser.rs`](src/parser/token_parser.rs) | Done ✅ | 41 tests, 완전한 파서 | ✅ |
| [`src/lib.rs`](src/lib.rs) | To-Do 📋 | `pub mod`만 있음, API 없음 | ✅ |
| [`src/parser/ui_renderer.rs`](src/parser/ui_renderer.rs) | To-Do 📋 | **파일 없음** | ✅ |
| [`src/pdf_renderer.rs`](src/pdf_renderer.rs) | To-Do 📋 | **파일 없음** | ✅ |
| [`src/html_renderer.rs`](src/html_renderer.rs) | To-Do 📋 | **파일 없음** | ✅ |
| [`src/markdown_renderer.rs`](src/markdown_renderer.rs) | To-Do 📋 | **파일 없음** | ✅ |
| [`src/editor_adapter.rs`](src/editor_adapter.rs) | To-Do 📋 | **파일 없음** | ✅ |
| [`src/main.rs`](src/main.rs) | To-Do 📋 | 레거시 토큰 기반 렌더링 사용 중 | ✅ |
| [`tests/integration_test.rs`](tests/integration_test.rs) | To-Do 📋 | **파일 없음** | ✅ |
| `docs/` | To-Do 📋 | **디렉토리 없음** | ✅ |

### 발견된 추가 사항

1. **`build.rs`**: 표준 [`slint_build::compile`](build.rs:2) — 특별한 수정 불필요
2. **`tests/fixtures/*.pgml`**: 현재 XML 형식 mockup. 통합 테스트 단계에서 실제 PGML 구문 fixture로 교체 필요
3. **`test_scroll_app/`**: 별도 테스트 디렉토리, kanban과 무관
4. **[`config.rs`](src/config.rs)**: 설정 모듈은 이미 완전히 구현됨 (`Preferences`, `load/save_preferences`, 플랫폼별 폰트 경로)
5. **[`table_editor.rs`](src/table_editor.rs)** / **[`table_handler.rs`](src/table_handler.rs)**: 레거시 테이블 편집 모듈 — main.rs 리팩토링 시 의존성 주의

---

## 의존성 그래프

```mermaid
flowchart TD
    subgraph Phase1["Phase 1 (Core) - ✅ Done"]
        AST["ast.rs"] --> Error["error.rs"]
        Error --> Parser["token_parser.rs"]
    end

    subgraph Phase2["Phase 2 (API & Renderers) - 📋 To-Do"]
        direction TB
        API["004: 공개 API\nlib.rs"] --> UI["UI 렌더러\nui_renderer.rs"]
        API --> PDF["PDF 렌더러\npdf_renderer.rs"]
        API --> HTML["HTML 렌더러\nhtml_renderer.rs"]
        API --> MD["Markdown 렌더러\nmarkdown_renderer.rs"]
    end

    subgraph Phase3["Phase 3 (Editor Integration) - 📋 To-Do"]
        direction TB
        UI --> ADAPTER["어댑터\neditor_adapter.rs"]
        ADAPTER --> MAIN["main.rs 리팩토링"]
    end

    subgraph Phase4["Phase 4 (QA) - 📋 To-Do"]
        direction TB
        ALL["모든 렌더러 + API"] --> TEST["통합 테스트\nintegration_test.rs"]
        ALL --> DOCS["API 문서\ndocs/"]
        MAIN --> CLEANUP["레거시 정리"]
        TEST --> CLEANUP
    end

    Phase1 --> Phase2
    Phase2 --> Phase3
    Phase3 --> Phase4
```

## 📋 Phase 0: pgml 크레이트 분리 (25 Tasks) — 신규

> 목표: `pgml_editor` 모노크레이트에서 순수 파서 라이브러리 `pgml` 크레이트를 분리한다.
> 참조: [`plans/pgml_crate_separation.md`](plans/pgml_crate_separation.md)

---

### [0-PREP] 사전 준비 (`pgml-sep-000`)

**의존성:** 없음

**작업 내용:**
1. Git 브랜치 생성: `chore/pgml-crate-separation`
2. 현재 `main` 브랜치에서 `cargo test` 전구간 통과 확인
3. 현재 `main` 브랜치에서 `cargo build` 정상 동작 확인

---

### Phase 1: `pgml` 크레이트 생성 (순수 파서 코어) (7 Tasks)

#### [P1-CORE] Workspace + pgml crate 초기화 (`pgml-sep-001`)

**작업 내용:**
1. 루트 `Cargo.toml`에 `[workspace]` 추가
   ```toml
   [workspace]
   resolver = "2"
   members = ["pgml", "pgml_editor"]
   ```
2. `pgml/` 디렉토리 생성
3. `pgml/Cargo.toml` 생성 (serde + chrono + thiserror만 의존)
4. 기존 `Cargo.toml`의 `[package]` 정보는 `pgml_editor`용으로 유지

**참고 파일:** [`Cargo.toml`](Cargo.toml)

**검증:** `cargo build --workspace` 실패하지 않음 (아직 pgml_editor의 import 변경 전이므로 경고는 허용)

---

#### [P1-CORE] 코어 파일 복사 — lexer, ast, token_parser (`pgml-sep-002`)

**의존성:** `pgml-sep-001`

**작업 내용:**
1. `src/parser/lexer/` → `pgml/src/lexer/` (그대로 복사)
2. `src/parser/ast.rs` → `pgml/src/ast.rs` (그대로 복사)
3. `src/parser/token_parser/` → `pgml/src/parser/` (단일 파일로 통합 또는 모듈 유지)
4. 각 파일의 `crate::` import 경로를 `pgml::`로 변경 (내부 참조)
5. `pub use` 경로 조정

**참고 파일:** [`src/parser/lexer/`](src/parser/lexer/), [`src/parser/ast.rs`](src/parser/ast.rs), [`src/parser/token_parser/`](src/parser/token_parser/)

**검증:** `cd pgml && cargo build`

---

#### [P1-CORE] span.rs 분리 — SpanData/CellData만 pgml로 (`pgml-sep-003`)

**의존성:** `pgml-sep-002`

**작업 내용:**
1. `src/parser/span.rs` → `pgml/src/span.rs`로 복사
2. **`ProcessedLine` struct 제거** (pgml_editor가 소유)
3. `SpanData`, `CellData`, `escape_html()`, `is_valid_html_color()`만 유지
4. `use pgml::` 경로로 내부 참조 변경

**참고 파일:** [`src/parser/span.rs`](src/parser/span.rs)

**검증:** `cd pgml && cargo build`

---

#### [P1-CORE] error.rs 복사 (`pgml-sep-004`)

**의존성:** `pgml-sep-002`

**작업 내용:**
1. `src/error.rs` → `pgml/src/error.rs`로 복사
2. `ParseError`, `RenderError` 타입 유지
3. `use pgml::` 경로로 내부 참조 변경
4. `src/error.rs`는 `pgml_editor`에도 임시로 남겨둠 (import 변경 단계에서 제거)

**참고 파일:** [`src/error.rs`](src/error.rs)

**검증:** `cd pgml && cargo build`

---

#### [P1-CORE] renderer.rs 재구성 (`pgml-sep-005`)

**의존성:** `pgml-sep-003`, `pgml-sep-004`

**작업 내용:**
1. `src/parser/renderer.rs` → `pgml/src/renderer.rs`로 복사
2. re-export 재구성: `pub use` only `SpanData`, `CellData`, `escape_html`, `is_valid_html_color`
3. **`ProcessedLine`, `legacy_renderer` re-export 제거** (pgml_editor 소유)
4. `use pgml::` 경로로 내부 참조 변경

**참고 파일:** [`src/parser/renderer.rs`](src/parser/renderer.rs)

**검증:** `cd pgml && cargo build`

---

#### [P1-CORE] pgml/src/lib.rs 작성 (`pgml-sep-006`)

**의존성:** `pgml-sep-002`~`pgml-sep-005`

**작업 내용:**
1. `pgml/src/lib.rs` 신규 생성
2. `pub mod` 선언: `ast`, `lexer`, `parser`, `span`, `error`, `renderer`
3. `Renderer` trait 정의
   ```rust
   pub trait Renderer {
       type Output;
       fn render(&self, doc: &Document) -> Result<Self::Output, RenderError>;
   }
   ```
4. `parse_pgml()`, `parse_pgml_with_title()` 함수 구현
5. 현재 `src/lib.rs`의 내용을 참고하여 구현

**참고 파일:** [`src/lib.rs`](src/lib.rs), [`plans/pgml_crate_separation.md §3.1`](plans/pgml_crate_separation.md:116)

**검증:** `cd pgml && cargo build && cargo test`

---

#### [P1-CORE] pgml 단독 빌드 + 테스트 (`pgml-sep-007`)

**의존성:** `pgml-sep-006`

**작업 내용:**
1. `cd pgml && cargo build` — 오류 없이 빌드되는지 확인
2. `cd pgml && cargo test` — 모든 테스트 통과 확인
3. `cd pgml && cargo clippy` — 경고 0 확인
4. pgml 의존성 목록에서 slint, printpdf, rfd, tokio, bumpalo 등 UI 의존성이 없는지 확인

**검증:** `cargo build && cargo test && cargo clippy` (pgml 디렉토리 내)

---

### Phase 2: pgml 크레이트 검증 (1 Task)

#### [P2-VERIFY] pgml 단독 검증 (`pgml-sep-008`)

**의존성:** `pgml-sep-007`

**작업 내용:**
1. `pgml::parse_pgml()` 함수에 간단한 PGML 문자열을 입력하여 AST 출력 확인
2. `Renderer` trait이 UI 없이도 정의/컴파일되는지 확인
3. `pgml` 크레이트 단독 문서 생성 확인: `cargo doc -p pgml --no-deps`
4. Slint, skia 등 UI 의존성이 전혀 없는 순수 Rust 라이브러리임을 확인

**검증:** `cargo doc -p pgml --no-deps` 성공

---

### Phase 3: `pgml_editor` 크레이트 재구성 (8 Tasks)

#### [P3-EDITOR] pgml_editor/Cargo.toml 생성 (`pgml-sep-009`)

**의존성:** `pgml-sep-007`

**작업 내용:**
1. `pgml_editor/` 디렉토리 생성
2. `pgml_editor/Cargo.toml` 생성
   - 기존 `Cargo.toml`의 `[package]` 정보 계승
   - `pgml = { path = "../pgml" }` 의존성 추가
   - 기존 의존성(slint, printpdf, rfd, tokio 등) 유지
   - `build-dependencies`에 `slint-build` 유지
3. 루트 `Cargo.toml` workspace members에 `"pgml_editor"` 추가

**참고 파일:** [`Cargo.toml`](Cargo.toml), [`plans/pgml_crate_separation.md §3.3`](plans/pgml_crate_separation.md:183)

**검증:** `cargo build --workspace` (아직 소스 이동 전이므로 실패 예상, 구조만 확인)

---

#### [P3-EDITOR] 소스 파일 이동 — src/ → pgml_editor/src/ (`pgml-sep-010`)

**의존성:** `pgml-sep-009`

**작업 내용:**
1. `src/` → `pgml_editor/src/` 전체 이동 (mv)
   - `src/main.rs` → `pgml_editor/src/main.rs`
   - `src/lib.rs` → `pgml_editor/src/lib.rs`
   - `src/config.rs` → `pgml_editor/src/config.rs`
   - `src/editor_adapter.rs` → `pgml_editor/src/editor_adapter.rs`
   - `src/editor_handlers.rs` → `pgml_editor/src/editor_handlers.rs`
   - `src/html_renderer.rs` → `pgml_editor/src/html_renderer.rs`
   - `src/markdown_renderer.rs` → `pgml_editor/src/markdown_renderer.rs`
   - `src/pdf_exporter.rs` → `pgml_editor/src/pdf_exporter.rs`
   - `src/pdf_renderer.rs` → `pgml_editor/src/pdf_renderer.rs`
   - `src/table_editor.rs` → `pgml_editor/src/table_editor.rs`
   - `src/table_handler.rs` → `pgml_editor/src/table_handler.rs`
   - `src/handlers/` → `pgml_editor/src/handlers/`
   - `src/parser/ui/` → `pgml_editor/src/ui/` **(이름 변경)**
   - `src/parser/ui_renderer.rs` → `pgml_editor/src/ui_renderer.rs`
   - `src/parser/legacy_renderer.rs` → `pgml_editor/src/legacy_renderer.rs`
2. `build.rs` → `pgml_editor/build.rs`로 이동
3. `ui/` → `pgml_editor/ui/`로 이동 (Slint .slint 파일들)
4. `tests/` → `pgml_editor/tests/`로 이동

**주의:** `pgml/` 크레이트에 복사한 파일과 충돌 방지를 위해 원본은 이동 후 삭제

**검증:** `ls pgml_editor/src/`로 구조 확인

---

#### [P3-EDITOR] process_line.rs 생성 (ProcessedLine 분리) (`pgml-sep-011`)

**의존성:** `pgml-sep-010`

**작업 내용:**
1. `pgml_editor/src/process_line.rs` 신규 생성
2. `ProcessedLine` struct 정의 (기존 `src/parser/span.rs`에서 제거된 내용)
3. `SpanData` 참조를 `pgml::span::SpanData`로 변경
4. `CellData` 참조를 `pgml::span::CellData`로 변경
5. 필요한 `use pgml::span::{SpanData, CellData}` 추가

**참고 파일:** [`src/parser/span.rs`](src/parser/span.rs)의 `ProcessedLine` 부분, [`plans/pgml_crate_separation.md §4.2`](plans/pgml_crate_separation.md:251)

**검증:** `cargo build -p pgml_editor`의 에러 메시지로 참조 확인

---

#### [P3-EDITOR] 모든 import 경로 변경 (`pgml-sep-012`)

**의존성:** `pgml-sep-011`

**작업 내용:**
다음 파일들의 `use` 구문을 변경:
- `pgml_editor/src/lib.rs`: `pub use pgml::*` (Renderer trait re-export)
- `pgml_editor/src/ui_renderer.rs`:
  - `crate::parser::ast` → `pgml::ast`
  - `crate::parser::lexer` → `pgml::lexer`
  - `crate::error::RenderError` → `pgml::error::RenderError`
  - `crate::parser::renderer::ProcessedLine` → `crate::process_line::ProcessedLine`
  - `crate::parser::renderer::SpanData` → `pgml::span::SpanData`
  - `crate::Renderer` → `pgml::Renderer`
- `pgml_editor/src/ui/*.rs`: `crate::parser::ast` → `pgml::ast`
- `pgml_editor/src/handlers/mod.rs`: `pgml_editor::parse_pgml` → `pgml::parse_pgml`
- `pgml_editor/src/editor_adapter.rs`:
  - `pgml_editor::parser::renderer::ProcessedLine` → `crate::process_line::ProcessedLine`
  - `pgml_editor::parser::renderer::SpanData` → `pgml::span::SpanData`
- `pgml_editor/src/html_renderer.rs`: `crate::parser::*` → `pgml::*`
- `pgml_editor/src/markdown_renderer.rs`: `crate::parser::*` → `pgml::*`
- `pgml_editor/src/pdf_renderer.rs`: `crate::parser::*` → `pgml::*`
- `pgml_editor/src/legacy_renderer.rs`:
  - `crate::parser::lexer` → `pgml::lexer`
  - `crate::parser::span::SpanData` → `pgml::span::SpanData`

**참고 파일:** affected files 목록 전체

**검증:** `cargo build -p pgml_editor` 성공

---

#### [P3-EDITOR] parser/ui/ → pgml_editor/src/ui/ 경로 조정 (`pgml-sep-013`)

**의존성:** `pgml-sep-012`

**작업 내용:**
1. `pgml_editor/src/ui/mod.rs`의 import 경로 변경
   - `crate::parser::ui::heading` → `crate::ui::heading`
   - `super::ui::heading` → `crate::ui::heading`
2. `pgml_editor/src/ui_renderer.rs`의 import 경로 변경
   - `crate::parser::ui::block_raw_line_count` → `crate::ui::block_raw_line_count`
   - `crate::parser::ui::render_block_with_raw` → `crate::ui::render_block_with_raw`
3. 각 ui/*.rs 파일의 `use crate::parser::*` → `use pgml::*` 및 `use crate::*` 조정

**검증:** `cargo build -p pgml_editor` 성공

---

#### [P3-EDITOR] main.rs + build.rs + Slint 파일 경로 조정 (`pgml-sep-014`)

**의존성:** `pgml-sep-013`

**작업 내용:**
1. `pgml_editor/build.rs`의 Slint 컴파일 경로 확인 및 조정
   ```rust
   slint_build::compile("../ui/editor.slint").unwrap();  // ← pgml_editor/ui/로 변경
   ```
   → `slint_build::compile("ui/editor.slint").unwrap();`
2. `pgml_editor/src/main.rs`에서 `slint::include_modules!()` 확인
3. `ui/` 디렉토리 내 `.slint` 파일들의 상대 import 경로 확인 (예: `../theme.slint` → `theme.slint`)

**참고 파일:** [`build.rs`](build.rs), [`pgml_editor/src/main.rs`], [`ui/editor.slint`](ui/editor.slint)

**검증:** `cargo build -p pgml_editor` 성공

---

#### [P3-EDITOR] src/parser/ 잔여 파일 정리 (`pgml-sep-015`)

**의존성:** `pgml-sep-014`

**작업 내용:**
1. 원본 `src/parser/` 디렉토리 삭제 (모든 파일이 pgml/ 또는 pgml_editor/로 이동 완료)
2. 원본 `src/error.rs` 삭제 (pgml/로 이동 완료)
3. 원본 `src/lib.rs` 삭제 (pgml/로 이동 완료, pgml_editor/lib.rs 새로 생성)
4. 원본 `ui/` 디렉토리 삭제 (pgml_editor/ui/로 이동 완료)
5. 원본 `tests/` 디렉토리 삭제 (pgml_editor/tests/로 이동 완료)
6. 원본 `build.rs` 삭제 (pgml_editor/build.rs로 이동 완료)

**검증:** `ls src/`에 parser/, error.rs, lib.rs 등이 없어야 함

---

### Phase 4: 통합 검증 (3 Tasks)

#### [P4-INTEG] 전체 빌드 + 테스트 (`pgml-sep-016`)

**의존성:** `pgml-sep-015`

**작업 내용:**
1. `cargo build --workspace` 성공 확인
2. `cargo test --workspace` 전체 테스트 통과 확인
3. `cargo clippy --workspace` 경고 0 확인

**검증:** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace`

---

#### [P4-INTEG] pgml 단독 문서 생성 (`pgml-sep-017`)

**의존성:** `pgml-sep-016`

**작업 내용:**
1. `cargo doc -p pgml --no-deps` 실행
2. 생성된 문서 확인 (target/doc/pgml/index.html)
3. 공개 API(`parse_pgml`, `Renderer` trait, AST 타입 등)가 모두 문서화되었는지 확인

**검증:** `cargo doc -p pgml --no-deps` 성공

---

#### [P4-INTEG] 바이너리 실행 검증 (`pgml-sep-018`)

**의존성:** `pgml-sep-016`

**작업 내용:**
1. `cargo run -p pgml_editor` 실행
2. UI 정상 렌더링 확인 (윈도우가 열리는지)
3. PGML 문서 로드 및 파싱 정상 동작 확인
4. 각종 편집 기능(파일 열기/저장, 테이블 편집, 스타일 적용) 정상 동작 확인

**검증:** 앱이 정상 실행되고 문서가 렌더링됨

---

### Phase 5: 정리 및 문서화 (4 Tasks)

#### [P5-CLEAN] docs/ARCHITECTURE.md 업데이트 (`pgml-sep-019`)

**의존성:** `pgml-sep-018`

**작업 내용:**
1. `docs/ARCHITECTURE.md` 읽고 현재 구조 반영
2. pgml + pgml_editor 2-크레이트 구조로 다이어그램 업데이트
3. 크레이트 간 의존성 관계 설명 추가
4. `plans/pgml_crate_separation.md`의 Mermaid 다이어그램 참고

**참고 파일:** [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md), [`plans/pgml_crate_separation.md §7`](plans/pgml_crate_separation.md:447)

---

#### [P5-CLEAN] docs/API.md 업데이트 (`pgml-sep-020`)

**의존성:** `pgml-sep-018`

**작업 내용:**
1. `docs/API.md` 읽고 현재 API 명세 반영
2. `pgml` 크레이트의 공개 API (`parse_pgml`, `Renderer` trait, AST 타입 등) 문서화
3. `pgml_editor` 크레이트의 공개 API 문서화

**참고 파일:** [`docs/API.md`](docs/API.md)

---

#### [P5-CLEAN] README.md 업데이트 (`pgml-sep-021`)

**의존성:** `pgml-sep-018`

**작업 내용:**
1. `README.md` 읽고 현재 상태 반영
2. 프로젝트 구조 설명을 2-크레이트 구조로 업데이트
3. pgml 라이브러리 사용 예제 추가
4. 빌드 방법 업데이트

**참고 파일:** [`README.md`](README.md)

---

#### [P5-CLEAN] kanban.md 최종 업데이트 (`pgml-sep-022`)

**의존성:** `pgml-sep-021`

**작업 내용:**
1. 완료된 pgml 분리 작업들을 kanban에서 ✅ 표시
2. 진행 상황 테이블 업데이트
3. 이 섹션(Phase 0: pgml 크레이트 분리)의 상태를 "진행 중"에서 "완료"로 변경

**참고 파일:** [`kanban.md`](kanban.md)

---

## 의존성 그래프 (pgml 분리 관련)

```mermaid
graph TB
    subgraph "Phase 1: pgml crate"
        P1_1["pgml-sep-001: Workspace + Cargo.toml"]
        P1_2["pgml-sep-002: lexer, ast, parser 복사"]
        P1_3["pgml-sep-003: span.rs 분리"]
        P1_4["pgml-sep-004: error.rs 복사"]
        P1_5["pgml-sep-005: renderer.rs 재구성"]
        P1_6["pgml-sep-006: lib.rs + API"]
        P1_7["pgml-sep-007: pgml 단독 빌드"]

        P1_1 --> P1_2
        P1_2 --> P1_3
        P1_2 --> P1_4
        P1_3 --> P1_5
        P1_4 --> P1_5
        P1_5 --> P1_6
        P1_6 --> P1_7
    end

    subgraph "Phase 2: Verify"
        P2["pgml-sep-008: pgml 검증"]
        P1_7 --> P2
    end

    subgraph "Phase 3: pgml_editor"
        P3_1["pgml-sep-009: editor Cargo.toml"]
        P3_2["pgml-sep-010: src/ 이동"]
        P3_3["pgml-sep-011: process_line.rs"]
        P3_4["pgml-sep-012: import 변경"]
        P3_5["pgml-sep-013: ui/ 경로 조정"]
        P3_6["pgml-sep-014: build.rs/슬린트 경로"]
        P3_7["pgml-sep-015: 잔여 파일 정리"]

        P2 --> P3_1
        P3_1 --> P3_2
        P3_2 --> P3_3
        P3_3 --> P3_4
        P3_4 --> P3_5
        P3_5 --> P3_6
        P3_6 --> P3_7
    end

    subgraph "Phase 4: Integration"
        P4_1["pgml-sep-016: 전체 빌드+테스트"]
        P4_2["pgml-sep-017: pgml 문서 생성"]
        P4_3["pgml-sep-018: 바이너리 실행"]

        P3_7 --> P4_1
        P4_1 --> P4_2
        P4_1 --> P4_3
    end

    subgraph "Phase 5: Cleanup"
        P5_1["pgml-sep-019: ARCHITECTURE.md"]
        P5_2["pgml-sep-020: API.md"]
        P5_3["pgml-sep-021: README.md"]
        P5_4["pgml-sep-022: kanban.md"]

        P4_1 --> P5_1
        P4_1 --> P5_2
        P4_1 --> P5_3
        P5_1 --> P5_4
        P5_2 --> P5_4
        P5_3 --> P5_4
    end
```

## 작업 순서 권장 (기존 Phase 2-4는 pgml 분리 완료 후 진행)

1. **Phase 0 → 1 → 2 → 3 → 4 → 5**: pgml 크레이트 분리 (순차 진행)
2. **그 이후**: 기존 kanban Phase 2-4 (API + 렌더러 + 에디터 통합 + QA) 재개
3. **그 이후**: Phase 6 (FormatFlags 리팩토링) 진행

---

## 📋 Phase 6: FormatFlags 리팩토링 (Italic Typestate) (5 Tasks) — 신규

> **ADR-003** ([`plans/italic_typestate_adr.md`](plans/italic_typestate_adr.md)) — Bitflags 기반 `FormatFlags(u8)` Newtype 도입으로 `bool` 플래그 5개를 단일 비트필드로 대체
>
> **⚠️ 선행 조건:** Phase 0 (pgml 크레이트 분리) 완료 후 진행

| ID | 작업명 | 상태 | 비고 |
|:---|:-------|:----:|:-----|
| `pgml-formatflags-000` | **hotfix-ux-002 선적용** — `to_unicode_italic()` 제거, `span.text.clone()` 대체 | 📋 To-Do (crate 분리 후) | [`kanban_hotfix.md`](kanban_hotfix.md) 참조 |
| `pgml-formatflags-001` | **`FormatFlags(u8)` 정의** — `bitflags` crate 도입, `SpanData` bool 5개 → `flags: FormatFlags` 교체 | 📋 To-Do (crate 분리 후) | [`pgml/src/span.rs`](pgml/src/span.rs), [`pgml_editor/src/ui_renderer.rs`](pgml_editor/src/ui_renderer.rs) |
| `pgml-formatflags-002` | **`ActiveAttrs` bool 플래그 교체** — 내부 bool 5개 → `FormatFlags` 단일 필드 | 📋 To-Do (crate 분리 후) | [`pgml/src/parser/inline.rs`](pgml/src/parser/inline.rs) |
| `pgml-formatflags-003` | **렌더러 조건문 업데이트** — `if italic` → `if flags.contains(ITALIC)` | 📋 To-Do (crate 분리 후) | `html_renderer.rs`, `markdown_renderer.rs`, `legacy_renderer.rs`, `editor_adapter.rs` |
| `pgml-formatflags-004` | **Slint UI 타입 업데이트** — `italic: bool` → `flags: int` | 📋 To-Do (crate 분리 후) | [`pgml_editor/ui/types.slint`](pgml_editor/ui/types.slint) |

**Progress:** 0/5 (0%)
