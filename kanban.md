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

## ✅ Phase 2: API 및 렌더러 (5 Tasks) — 재검증 완료

---

### [API] 공개 API 인터페이스 정의 (`pgml-arch-refactor-004`) — ✅ Done

**의존성:** 없음 (Phase 1만 있으면 됨)

**현재 상태:** ✅ [`pgml/src/lib.rs`](pgml/src/lib.rs)에 [`parse_pgml()`](pgml/src/lib.rs:36), [`parse_pgml_with_title()`](pgml/src/lib.rs:48), [`Renderer` trait](pgml/src/lib.rs:65) **구현 완료**. (구 `src/lib.rs`는 [`pgml_editor/src/lib.rs`](pgml_editor/src/lib.rs)로 이전)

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

### [RENDERER] UI 렌더러 (AST to ProcessedLine) (`pgml-renderer-ui-001`) — ✅ Done

**의존성:** `pgml-arch-refactor-004`

**현재 상태:** ✅ [`pgml_editor/src/ui_renderer.rs`](pgml_editor/src/ui_renderer.rs)에 [`UIRenderer`](pgml_editor/src/ui_renderer.rs) + `impl Renderer` **구현 완료**. 레거시 [`convert_pgml_to_rich_text_by_lines()`](pgml_editor/src/legacy_renderer.rs:13)는 `legacy_renderer.rs`로 이전됨.

**작업 내용:**
1. [`src/parser/ui_renderer.rs`](src/parser/ui_renderer.rs) 신규 생성
2. `UIRenderer` 구조체 구현 (`Renderer` 트레이트 impl, `Output = Vec<ProcessedLine>`)
3. [`ProcessedLine`](src/parser/renderer.rs:40)/[`SpanData`](src/parser/renderer.rs:3)는 `renderer.rs`에서 `use`로 재사용
4. 블록별 변환: Heading(h1-h6), Paragraph, CodeBlock, BlockQuote, List, Table, HorizontalRule, Footnote
5. 인라인 변환: [SpanAttr](src/parser/lexer.rs:12) to SpanData (Bold/Italic/Underline/Strikethrough/Color/Highlight/FootnoteRef)
6. [`src/parser/mod.rs`](src/parser/mod.rs)에 `pub mod ui_renderer;` 추가

---

### [RENDERER] PDF 렌더러 (AST 기반) (`pgml-renderer-pdf-001`) — ✅ Done

**의존성:** `pgml-arch-refactor-004`

**현재 상태:** ✅ [`pgml_editor/src/pdf_renderer.rs`](pgml_editor/src/pdf_renderer.rs)에 [`PdfRenderer`](pgml_editor/src/pdf_renderer.rs) + `impl Renderer` **구현 완료**. 레거시 [`pdf_exporter.rs`](pgml_editor/src/pdf_exporter.rs:3)는 아직 잔존 (정리 대상: `pgml-maintenance-cleanup-001`).

**작업 내용:**
1. [`src/pdf_renderer.rs`](src/pdf_renderer.rs) 신규 생성
2. `PdfRenderer` 구현 (`Renderer` 트레이트 impl, `Output = Vec<u8>`)
3. 블록 구조 인식, 헤더 레벨별 폰트 크기 조절, 표/코드블록 구조 인식
4. [`printpdf`](Cargo.toml:9) 크레이트 재사용
5. [`config.rs`](src/config.rs)의 `Preferences.font_paths` 활용

---

### [RENDERER] HTML 렌더러 (AST to HTML) (`pgml-renderer-html-001`) — ✅ Done

**의존성:** `pgml-arch-refactor-004`

**현재 상태:** ✅ [`pgml_editor/src/html_renderer.rs`](pgml_editor/src/html_renderer.rs)에 [`HtmlRenderer`](pgml_editor/src/html_renderer.rs) + `impl Renderer` **구현 완료**.

**작업 내용:**
1. [`src/html_renderer.rs`](src/html_renderer.rs) 신규 생성
2. `HtmlRenderer` 구현 (`Renderer` 트레이트 impl, `Output = String`)
3. 블록 매핑: Heading=h1~h6, Paragraph=p, CodeBlock=pre+code, BlockQuote=blockquote, List=ul/ol, Table=table, HR=hr
4. 인라인 매핑: Bold=strong, Italic=em, Underline=u, Strikethrough=s, Color=span style, Highlight=mark, FootnoteRef=sup
5. [`escape_html()`](src/parser/renderer.rs:14), [`is_valid_html_color()`](src/parser/renderer.rs:27)는 `renderer.rs`에서 import

---

### [RENDERER] Markdown 렌더러 (AST to Markdown) (`pgml-renderer-markdown-001`) — ✅ Done

**의존성:** `pgml-arch-refactor-004`

**현재 상태:** ✅ [`pgml_editor/src/markdown_renderer.rs`](pgml_editor/src/markdown_renderer.rs)에 [`MarkdownRenderer`](pgml_editor/src/markdown_renderer.rs) + `impl Renderer` **구현 완료**.

**작업 내용:**
1. [`src/markdown_renderer.rs`](src/markdown_renderer.rs) 신규 생성
2. `MarkdownRenderer` 구현 (`Renderer` 트레이트 impl, `Output = String`)
3. 블록 매핑: Heading=# text, Paragraph=text, CodeBlock=```, BlockQuote=>, List=- / 1., Table=GFM pipe, HR=---, Footnote=[^label]
4. 인라인 매핑: Bold=**text**, Italic=*text*, Underline=\<u\>(HTML fallback), Strikethrough=~~text~~, FootnoteRef=[^idx]
5. 지원 불가 요소(Color/Highlight)는 `preserve_unsupported` 플래그에 따라 에러 또는 주석 처리

---

## ✅ Phase 3: 에디터 통합 (2 Tasks) — 재검증 완료

---

### [EDITOR] UI 어댑터 (Document to Slint Model) (`pgml-editor-adapter-001`) — ✅ Done

**의존성:** `pgml-renderer-ui-001`

**현재 상태:** ✅ [`pgml_editor/src/editor_adapter.rs`](pgml_editor/src/editor_adapter.rs)에 [`document_to_line_model()`](pgml_editor/src/editor_adapter.rs) **구현 완료**.

**작업 내용:**
1. [`src/editor_adapter.rs`](src/editor_adapter.rs) 신규 생성
2. `UIRenderer`가 생성한 `Vec<ProcessedLine>`을 Slint [`VecModel<LineData>`](ui/editor.slint:15)로 변환하는 `document_to_line_model()` 구현
3. [`SpanData`](ui/editor.slint:5) Slint struct과 [`renderer.rs`](src/parser/renderer.rs:3)의 SpanData 연결

---

### [EDITOR] main.rs 리팩토링 (`pgml-editor-main-001`) — ✅ Done

**의존성:** `pgml-editor-adapter-001`

**현재 상태:** ✅ 파싱/렌더링 로직이 [`pgml_editor/src/lib.rs`](pgml_editor/src/lib.rs:19)의 모듈(`ui_renderer`, `editor_adapter`)로 분리됨. UI 콜백은 [`handlers/`](pgml_editor/src/handlers/mod.rs)로 이관.

**작업 내용:**
1. [`main.rs`](src/main.rs)에서 파싱/렌더링 로직 제거
2. PGML-Core API(`parse_pgml()`, `UIRenderer`)로 대체
3. UI 콜백 핸들러(파일 제어, 라인 편집, 테이블 편집 등)는 **유지**
4. [`update_all_lines`](src/main.rs:39) 클로저 리팩토링

---

## ✅ Phase 4: 품질 보증 (3 Tasks) — 3 완료

---

### [TEST] 통합 테스트 (`pgml-integration-test-001`) — ✅ Done

**의존성:** 모든 렌더러 완료 후

**현재 상태:** ✅ [`pgml_editor/tests/integration_test.rs`](pgml_editor/tests/integration_test.rs) **구현 완료** — 9개 테스트 통과. 실제 PGML fixture [`sample_comprehensive.pgml`](pgml_editor/tests/fixtures/sample_comprehensive.pgml) 사용.

> ⚠️ **참고:** 현재 fixture 파일들(`sample_basic.pgml`, `sample_complex.pgml`, `sample_error.pgml`)은 XML 형식(\<pgml\>, \<paragraph\>)으로, 실제 PGML 문법이 아닙니다. 통합 테스트 작성 시 **실제 PGML 구문**을 사용한 새 fixture(`sample_comprehensive.pgml`)가 필요합니다.

**작업 내용:**
1. [`tests/integration_test.rs`](tests/integration_test.rs) 신규 생성
2. 전체 파이프라인(parse to render) 검증 통합 테스트
3. 각 렌더러(UI/PDF/HTML/Markdown) 출력 정확성 검증
4. [`tests/fixtures/sample_comprehensive.pgml`](tests/fixtures/) 신규 생성 (실제 PGML 구문)

---

### [DOCS] API 문서 (`pgml-docs-api-001`) — ✅ Done

**의존성:** `pgml-arch-refactor-004`, 모든 렌더러

**현재 상태:** ✅ `docs/` 디렉토리와 4개 문서(API, ARCHITECTURE, LANGUAGE_SPEC, MIGRATION_GUIDE) 모두 존재.

**생성 파일:**
- [`docs/API.md`](docs/API.md) — 공개 함수/트레이트 레퍼런스
- [`docs/LANGUAGE_SPEC.md`](docs/LANGUAGE_SPEC.md) — PGML 언어 명세
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — 시스템 아키텍처 개요
- [`docs/MIGRATION_GUIDE.md`](docs/MIGRATION_GUIDE.md) — 레거시 → 신규 API 마이그레이션 가이드

---

### [MAINTENANCE] 레거시 코드 정리 (`pgml-maintenance-cleanup-001`) — ✅ Done

**의존성:** `pgml-editor-main-001`, `pgml-integration-test-001`

**현재 상태:** ✅ `cleanup-dead-code-001`로 흡수 완료. `table_handler.rs`·`legacy_renderer.rs`(→ `convert_pgml_to_rich_text_by_lines`)·`editor_handlers.rs`(shim) 3파일 삭제, [`lib.rs`](pgml_editor/src/lib.rs) 모듈 선언 정리. `cargo clippy --workspace --all-targets -- -D warnings` 경고 0, `cargo test --workspace` 전체 통과(136 tests).

---

## 진행 상황 (pgml 분리) — ✅ 완료

| 구분 | Phase | Task | ID | 상태 |
|------|-------|------|----|------|
| ✅ | 0-PREP | 사전 준비 | pgml-sep-000 | **완료** |
| ✅ | P1-CORE | Workspace + pgml crate 초기화 | pgml-sep-001 | **완료** |
| ✅ | P1-CORE | 코어 파일 복사 (lexer, ast, parser) | pgml-sep-002 | **완료** |
| ✅ | P1-CORE | span.rs 분리 | pgml-sep-003 | **완료** |
| ✅ | P1-CORE | error.rs 복사 | pgml-sep-004 | **완료** |
| ✅ | P1-CORE | renderer.rs 재구성 | pgml-sep-005 | **완료** |
| ✅ | P1-CORE | pgml/src/lib.rs 작성 (API) | pgml-sep-006 | **완료** |
| ✅ | P1-CORE | pgml 단독 빌드 + 테스트 | pgml-sep-007 | **완료** |
| ✅ | P2-VERIFY | pgml 단독 검증 | pgml-sep-008 | **완료** |
| ✅ | P3-EDITOR | pgml_editor/Cargo.toml 생성 | pgml-sep-009 | **완료** |
| ✅ | P3-EDITOR | 소스 파일 이동 src/ → pgml_editor/src/ | pgml-sep-010 | **완료** |
| ✅ | P3-EDITOR | process_line.rs 생성 | pgml-sep-011 | **완료** |
| ✅ | P3-EDITOR | 모든 import 경로 변경 | pgml-sep-012 | **완료** |
| ✅ | P3-EDITOR | ui/ 경로 조정 | pgml-sep-013 | **완료** |
| ✅ | P3-EDITOR | build.rs/Slint 경로 조정 | pgml-sep-014 | **완료** |
| ✅ | P3-EDITOR | src/parser/ 잔여 파일 정리 | pgml-sep-015 | **완료** |
| ✅ | P4-INTEG | 전체 빌드 + 테스트 | pgml-sep-016 | **완료** |
| ✅ | P4-INTEG | pgml 단독 문서 생성 | pgml-sep-017 | **완료** |
| ✅ | P4-INTEG | 바이너리 실행 검증 | pgml-sep-018 | **완료** |
| ✅ | P5-CLEAN | ARCHITECTURE.md 업데이트 | pgml-sep-019 | **완료** |
| ✅ | P5-CLEAN | API.md 업데이트 | pgml-sep-020 | **완료** |
| ✅ | P5-CLEAN | README.md 업데이트 | pgml-sep-021 | **완료** |
| ✅ | P5-CLEAN | kanban.md 최종 업데이트 | pgml-sep-022 | **완료** |

**Progress:** ✅ 완료 (22/22) — 크레이트 분리 구조(커밋 `d9c2ead`)가 실제 반영·검증됨. `cargo build/test/clippy --workspace` 전구간 통과.

## 진행 상황 (기존 리팩토링)

| 구분 | Phase | Task | ID | 상태 |
|------|-------|------|----|------|
| ✅ | Phase 1 | AST 데이터 구조 | pgml-arch-refactor-001 | **완료** |
| ✅ | Phase 1 | 에러 처리 타입 | pgml-arch-refactor-002 | **완료** |
| ✅ | Phase 1 | Token to AST Parser | pgml-arch-refactor-003 | **완료** |
| ✅ | Phase 2 | 공개 API 인터페이스 | pgml-arch-refactor-004 | **완료** |
| ✅ | Phase 2 | UI 렌더러 | pgml-renderer-ui-001 | **완료** |
| ✅ | Phase 2 | PDF 렌더러 | pgml-renderer-pdf-001 | **완료** |
| ✅ | Phase 2 | HTML 렌더러 | pgml-renderer-html-001 | **완료** |
| ✅ | Phase 2 | Markdown 렌더러 | pgml-renderer-markdown-001 | **완료** |
| ✅ | Phase 3 | UI 어댑터 | pgml-editor-adapter-001 | **완료** |
| ✅ | Phase 3 | main.rs 리팩토링 | pgml-editor-main-001 | **완료** |
| ✅ | Phase 4 | 통합 테스트 | pgml-integration-test-001 | **완료** |
| ✅ | Phase 4 | API 문서 | pgml-docs-api-001 | **완료** |
| ✅ | Phase 4 | 레거시 정리 | pgml-maintenance-cleanup-001 | **완료** |

**Progress:** 13/13 (100%) — 전 태스크 완료.

---

## 🔄 상태 동기화 노트 (2026-07-17)

크레이트 분리 완료(`d9c2ead`) 이후 실제 소스를 라인 단위로 재검증한 결과, Phase 2~4의 대부분 태스크가 **이미 구현 완료**되었음을 확인. 보드를 코드 현실에 맞게 동기화함.

| 태스크 (ID) | 이전 표기 | 실제 상태 (근거) | 동기화 결과 |
|-------------|----------|------------------|:-----------:|
| 공개 API (`pgml-arch-refactor-004`) | To-Do 📋 | [`parse_pgml()`](pgml/src/lib.rs:36) · [`Renderer`](pgml/src/lib.rs:65) | ✅ Done |
| UI 렌더러 (`pgml-renderer-ui-001`) | To-Do 📋 | [`UIRenderer`](pgml_editor/src/ui_renderer.rs) + `impl Renderer` | ✅ Done |
| PDF 렌더러 (`pgml-renderer-pdf-001`) | To-Do 📋 | [`PdfRenderer`](pgml_editor/src/pdf_renderer.rs) + `impl Renderer` | ✅ Done |
| HTML 렌더러 (`pgml-renderer-html-001`) | To-Do 📋 | [`HtmlRenderer`](pgml_editor/src/html_renderer.rs) + `impl Renderer` | ✅ Done |
| Markdown 렌더러 (`pgml-renderer-markdown-001`) | To-Do 📋 | [`MarkdownRenderer`](pgml_editor/src/markdown_renderer.rs) + `impl Renderer` | ✅ Done |
| UI 어댑터 (`pgml-editor-adapter-001`) | To-Do 📋 | [`document_to_line_model()`](pgml_editor/src/editor_adapter.rs) | ✅ Done |
| main.rs 리팩토링 (`pgml-editor-main-001`) | To-Do 📋 | [`pgml_editor/src/lib.rs`](pgml_editor/src/lib.rs:19) 모듈 분리 + [`handlers/`](pgml_editor/src/handlers/mod.rs) | ✅ Done |
| 통합 테스트 (`pgml-integration-test-001`) | To-Do 📋 | [`integration_test.rs`](pgml_editor/tests/integration_test.rs) 9 tests 통과 | ✅ Done |
| API 문서 (`pgml-docs-api-001`) | To-Do 📋 | [`docs/`](docs) 4문서 존재 | ✅ Done |
| 레거시 정리 (`pgml-maintenance-cleanup-001`) | To-Do 📋 | [`legacy_renderer.rs:13`](pgml_editor/src/legacy_renderer.rs:13) · [`pdf_exporter.rs:3`](pgml_editor/src/pdf_exporter.rs:3) 잔존 | 📋 To-Do (잔여) |

**검증 명령:** `cargo test --workspace` → 전체 통과 (integration 9/9, mock 3/3). `todo!()`/`unimplemented!()` 스텁 0건.

### 발견된 추가 사항

1. **`build.rs`**: 표준 [`slint_build::compile`](build.rs:2) — 특별한 수정 불필요
2. **`tests/fixtures/*.pgml`**: ✅ 실제 PGML 구문 fixture([`sample_comprehensive.pgml`](pgml_editor/tests/fixtures/sample_comprehensive.pgml))로 교체 완료. (`sample_basic/complex/error.pgml`은 mock_parser용 XML mockup으로 유지)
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

    subgraph Phase2["Phase 2 (API & Renderers) - ✅ Done"]
        direction TB
        API["004: 공개 API\nlib.rs"] --> UI["UI 렌더러\nui_renderer.rs"]
        API --> PDF["PDF 렌더러\npdf_renderer.rs"]
        API --> HTML["HTML 렌더러\nhtml_renderer.rs"]
        API --> MD["Markdown 렌더러\nmarkdown_renderer.rs"]
    end

    subgraph Phase3["Phase 3 (Editor Integration) - ✅ Done"]
        direction TB
        UI --> ADAPTER["어댑터\neditor_adapter.rs"]
        ADAPTER --> MAIN["main.rs 리팩토링"]
    end

    subgraph Phase4["Phase 4 (QA) - ✅ Done"]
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

## ✅ Phase 6: FormatFlags 리팩토링 (Italic Typestate) (5 Tasks) — 완료

> **ADR-003** ([`plans/italic_typestate_adr.md`](plans/italic_typestate_adr.md)) — Bitflags 기반 `FormatFlags(u8)` Newtype 도입으로 `bool` 플래그 5개를 단일 비트필드로 대체
>
> **⚠️ 선행 조건:** Phase 0 (pgml 크레이트 분리) 완료 후 진행

| ID | 작업명 | 상태 | 비고 |
|:---|:-------|:----:|:-----|
| `pgml-formatflags-000` | **hotfix-ux-002 선적용** — `to_unicode_italic()` 제거, `span.text.clone()` 대체 | 완료 ✅ | [`kanban_hotfix.md`](kanban_hotfix.md) 참조 |
| `pgml-formatflags-001` | **`FormatFlags(u8)` 정의** — `bitflags` crate 도입, `SpanData` bool 5개 → `flags: FormatFlags` 교체 | 완료 ✅ | [`pgml/src/span.rs`](pgml/src/span.rs), [`pgml_editor/src/ui_renderer.rs`](pgml_editor/src/ui_renderer.rs) |
| `pgml-formatflags-002` | **`ActiveAttrs` bool 플래그 교체** — 내부 bool 5개 → `FormatFlags` 단일 필드 | 완료 ✅ | [`pgml/src/parser/inline.rs`](pgml/src/parser/inline.rs) |
| `pgml-formatflags-003` | **렌더러 조건문 업데이트** — `if italic` → `if flags.contains(ITALIC)` | 완료 ✅ | `html_renderer.rs`, `markdown_renderer.rs`, `legacy_renderer.rs`, `editor_adapter.rs` |
| `pgml-formatflags-004` | **Slint UI 타입 업데이트** — `italic: bool` → `flags: int` | 완료 ✅ | [`pgml_editor/ui/types.slint`](pgml_editor/ui/types.slint) |

**Progress:** 5/5 (100%) — Phase 6 완료(ADR-003 적용 · 백로그 상태판 `pgml-formatflags-000~004` 완료 기록과 정합)

---
## 🆕 검증 기반 잔여/신규 태스크 (2026-07-16)

> **근거:** `plans/` 11개 문서 + 본 kanban 전체를 실제 소스와 라인 단위 대조하고, `cargo test --workspace` / `cargo clippy --workspace --all-targets`를 실행한 결과.
> **결론:** 커널(크레이트 분리) 및 주요 기능 요구사항은 구현됨. 아래는 (a) 완료 기준 미달, (b) 계획 잔여 항목.
> **⚠️ WIP=1 준수:** 본 목록은 백로그이며, 착수 시 1건씩 `[In Progress]`로 승격한다. 완료 시 보드에서 삭제(Vaporization).

### 📊 검증 결과 요약

| 구분 | 개수 | 해당 문서 |
|:---|:---:|:---|
| ✅ 완전 반영 | 7 | `pgml_crate_separation`, `phase5_task1_ui_renderer_split`, `ui_renderer_fix`, `list_table_rendering_fix`, `bug_fix_plan`, `focusscope_table_architecture`, `tab_column_architecture` |
| ⚠️ 부분 반영 | 3 | `phase5_tasks_2_to_5_plan`, `table_title_delimiter_syntax`, `cleanup_after_crate_separation` |
| ⛔ 미착수(설계상 예정) | 1 | `italic_typestate_adr` (ADR-003 / Phase 6) |

### 📋 백로그 상태판

| ID | Task | 우선순위 | 대상 | 출처 | 상태 |
|:---|:---|:---:|:---|:---|:---:|
| `pgml-refactor-5-3` | lexer 모듈 분리 (`lexer/{table,code,list,inline}.rs`) | **상** | `pgml/src/lexer/*` | `phase5_tasks_2_to_5_plan` Task 5-3 | 완료 ✅ |
| `pgml-formatflags-000~004` | Phase 6 FormatFlags (ADR-003) | **상** | `pgml/…`, `ui/types.slint` | `italic_typestate_adr` | 완료 ✅ |
| `pgml-hotfix-*` | hotfix 5종 (PDF×2 / UX×2 / perf×1) | 상·중 | `kanban_hotfix.md` | `kanban_hotfix.md` | 완료/흡수 완료 (A2 실측) |
| `PERF-1` | **렉서 토큰화 O(n²) 제거** — A3 실측으로 발견(2배 규모 → 토큰화 4배) | **최상** | `pgml/src/lexer/{inline,code}.rs` | `plans/project_backlog.md` A3 절 | 완료 ✅ (10k 26,570ms → 20.81ms · 선형 확인 · 410 passed/0 failed · clippy 0) |

### 🛠️ 상세 명세

#### `pgml-refactor-5-3`: lexer 모듈 분리 — ✅ 완료
- **작업(완료):** 1099줄 단일 `lexer/mod.rs`를 `lexer/{mod,table,code,list,inline,tests}.rs`로 분리. `mod.rs`(322줄)는 토큰 정의(`Token`/`SpanAttr`/`ColorVal`)·`Lexer` 상태·`tokenize()` 루프·영역별 디스패치(`parse_tag`)만 보유.
  - `table.rs`(144) — `extract_table_name` + 여는/닫는 태그 술어(`is_table_open_tag`/`is_table_close_tag`) + WYSIWYG 복원 경로(`next_broken_table_tag`). 주 경로와 복원 경로가 **같은 술어를 공유**(N2 규칙 불일치 제거).
  - `code.rs`(80) — 코드 블록 리터럴 본문 수집 + `[CD lang]` 여는 태그(라인 시작 게이트).
  - `list.rs`(66) — `leading_indent()` + 목록·인용 표식(`next_list_marker`).
  - `inline.rs`(397) — 개별/일괄 닫기 태그, 복합 span 분해, 색상 4형식 파서, 텍스트 수집, 백틱 이스케이프.
  - `tests.rs`(347) — 기존 렉서 테스트 23건 **이동만**(단언 무변경).
- **호환성:** 공개 표면·외부 import 경로(`crate::parser::lexer::{Token, SpanAttr, ColorVal, Lexer}`) **불변**. 로직 무변경 이동.
- **검증(실행 출력):** `cargo build --workspace` 성공 · `cargo test --workspace` **397 passed / 0 failed**(기준선과 동일, `pgml` lib 127건 유지) · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0**.
- **미검증/주의:** `cargo fmt --all -- --check` 는 **기준선부터 실패**(저장소 전역 276 diffs). 이번 작업으로 새로 생긴 실패가 아니며, 렉서 영역 diff는 34 → 28로 감소. fmt 정합화는 별도 결정 대상.
- **동작 등가성 한계(정직 기록):** 토큰 스트림의 바이트 단위 차분 비교는 수행하지 않았다. 등가성 근거는 ①기계적 이동 ②전체 397 테스트 통과 ③디스패치 판정 순서 보존이다.

---

## ✅ Sprint 1 — 버그 안정화 및 정합성 (완료)

> 출처: [`plans/sprint_roadmap.md`](plans/sprint_roadmap.md) · 상세: [`plans/sprint1_stabilization.md`](plans/sprint1_stabilization.md)
> **WIP=1 준수** — 완료 항목은 보드에서 제거(Vaporization)되며, 아래는 결과 기록만 남긴다.

| 항목 | 결과 |
|------|:----:|
| 시작 문서 경로 정합성 (규칙 SSOT 우선 + 커밋 폴백 + 토스트) | ✅ |
| 파싱 실패 사용자 노출 (한글 `ParseError` 토스트, 중복 억제) | ✅ |
| HTML 표 `<caption>` 위치 / 각주 앵커 `id="fnN"` 정합 | ✅ |
| 링크(`[L=...]`) 미지원 확정 — 툴바/콜백 제거 | ✅ |
| `NodeId` 역직렬화 카운터 동기화 | ✅ |
| 개행(CRLF/후행) 정규화 | ✅ |
| `config.rs` 진단 = rust-analyzer 오탐 (코드 변경 없음) | ✅ |

**검증:** `cargo build/test/clippy --workspace --all-targets` → 전구간 통과, 경고 0.

**회고:** `Documents/Sprint1_Retrospective.md` (**로컬 전용 · 저장소 미수록**) — 커밋본 대체 정본은 본 절의 결과 표이며, 회고 형식 참조는 [`plans/sprint8_retrospective.md`](plans/sprint8_retrospective.md)

---

## ✅ Sprint 2 — 스펙 검증 및 문서 동기화 (완료)

> 출처: [`plans/sprint_roadmap.md`](plans/sprint_roadmap.md) · SDD: `Documents/SDD_Sprint2_Spec_Verification.md`
> **WIP=1 준수** — 완료 항목은 보드에서 제거(Vaporization)되며, 아래는 결과 기록만 남긴다.

| 항목 | 결과 |
|------|:----:|
| 유령 ParseError 5종 정책 확정 (구현 3 / 제거 2) | ✅ |
| `MismatchedCloseTag` 실검증 (열린 태그 스택) | ✅ |
| `InvalidHeaderLevel` 실검증 (`[H0]`, `[H7]`~`[H9]`) | ✅ |
| `InvalidColorValue` 실검증 (잘못된 HEX/RGB/CMYK) | ✅ |
| `MalformedTable` 제거 → 표 열 자동 패딩 정책 명문화 | ✅ |
| `UnexpectedEof` 제거 (`UnclosedTag`와 중복) | ✅ |
| 문서 동기화 (LANGUAGE_SPEC §1.1/§1.5/§1.6/§2.6/§5, API Feature Flags) | ✅ |
| 에러 트리거 회귀 테스트 (parser + integration) | ✅ |

**검증:** `cargo build/test/clippy --workspace --all-targets` → 전구간 통과, 경고 0 (pgml 56 + pgml_editor 41 + 통합 10 + mock 3).

**SDD:** `Documents/SDD_Sprint2_Spec_Verification.md`

---

## 🧭 Grammar Canon 확정 (ADR-004) — ✅ 완료

> **성격:** 구현 이전의 문법 정본 확정. 이후 모든 수정의 판정 기준을 고정하는 작업.
> **근거 흐름:** [`PGML_Editor_Development_Suggestions.md`](PGML_Editor_Development_Suggestions.md) → [`plans/plan_suggested.md`](plans/plan_suggested.md) → [`plans/grammar_canon_adr.md`](plans/grammar_canon_adr.md)
> **결정 방식:** 16건 전 항목 A안(권장안). 대시보드 [`plans/grammar_decision_dashboard.html`](plans/grammar_decision_dashboard.html)에서 선택 후 확정.

| 산출물 | 상태 |
|---|:---:|
| ADR-004 결정 기록 — [`plans/grammar_canon_adr.md`](plans/grammar_canon_adr.md) | ✅ |
| 문법 정본 개정 — [`docs/LANGUAGE_SPEC.md`](docs/LANGUAGE_SPEC.md) §1.1·§1.3·§1.5·§1.6·§2.1·§2.2·§2.6·§2.8·§3·§5 | ✅ |
| 구조 계약 개정 — [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)의 블록 span 계약 | 📋 D4 구현 시 동반 |

### 확정 요약

| ID | 결정 | ID | 결정 |
|---|---|---|---|
| G1 | 블록 태그는 라인 시작(선행 공백 허용)에서만 유효 | G9 | 코드 블록 내부는 리터럴 — 이스케이프 비활성 |
| G2 | 탭이 유일한 정본 구분자, 공백 4개는 읽기 관용 | G10 | 백틱 2개 = 리터럴 백틱 |
| G3 | 셀 개수는 구분자 개수로 결정, 빈 셀 위치 보존 | G11 | 셀 안 `[`는 백틱 이스케이프 필수 |
| G4 | TL/TB/TBL 동등, 원본 별칭 보존 | G12 | 주석은 줄 시작 전용 |
| G5 | 제목 구분자 `(` `:` `;` 3종, 공백형 비정본 | G13 | `# ` 관용 인정 |
| G6 | `[/TC]`는 전체 해제, 속성별 태그는 해당 속성만 | D2 | 설정은 OS 사용자 설정 경로 |
| G7 | CJK 이탤릭은 시각 효과 없음 유지, 렌더러 치환 금지 | D4 | `end_line` 포함 의미 + 호출 순서 통일 |
| G8 | 색상명 소문자 정규화 | D6 | 디자인 명칭 통일 + `DESIGN.md` 신설 |

### 미해결

| ID | 내용 | 해소 시점 |
|---|---|---|
| U1 | Slint 1.17.1 `TextInput`의 선택 시작점 **읽기** API 유무 (`set-selection-offsets`는 확인됨) | WS4-a 착수 직전 |

---

## ✅ Sprint 3 — 후속 결함 수정 (완료)

> 출처: [`plans/plan_suggested.md`](plans/plan_suggested.md) WS1~WS5. WIP=1 준수, 완료 항목 vaporize.
> 각 항목은 "수정 전 재현 테스트 → 수정 → 재현+전체 테스트 통과" 순서로 처리했다.

| ID | 결과 | 회귀 테스트 |
|---|:--:|---|
| `fs-save-path-001` | ✅ `document_path: Rc<RefCell<Option<PathBuf>>>` 분리 + 원자적 저장 [`atomic_write()`](pgml_editor/src/handlers/file.rs) | handlers::file 5 |
| `table-delete-alias-001` | ✅ `[/TBL]/[/TL]/[/TB]` 인식, 미발견 시 삭제 중단 + 오류 토스트 | table_editor 3 |
| `table-empty-cell-001` | ✅ 셀 경계마다 빈 셀 push, 완전 빈 줄은 셀 미생성, 말미 패딩 한정 (G3) | parser 3 |
| `table-serialize-ssot-001` | ✅ 별칭/구분자 보존(D1), 백틱 이스케이프, 4칸 공백 치환 제거, 셀 내 구분자 오류 표면화(D5) | table_editor 4 |
| `lexer-comment-url-001` | ✅ `//` 줄 시작(선행 공백 허용) 전용, URL 텍스트 보존 (D3) | lexer 2 |
| `render-line-mapping-001` | ✅ 시작 라인이 과거인 블록 전진 건너뛰기, 이후 블록 정상 렌더 | ui_renderer 1 |
| `cleanup-dead-code-001` | ✅ `table_handler.rs`·`legacy_renderer.rs`·`editor_handlers.rs` 삭제 + lib.rs 정리 | clippy 0 / 전체 |

**검증:** `cargo test --workspace` 136 통과(pgml 61 + pgml_editor 62 + 통합 10 + mock 3), `cargo clippy --workspace --all-targets -- -D warnings` 경고 0.

---

## ✅ Sprint 4 — 편집 경험 핵심 (완료)

> 출처: [`plans/sprint_roadmap.md`](plans/sprint_roadmap.md:110) Sprint 4 · 결정 기록(SSOT): [`plans/sprint4_decision_record.md`](plans/sprint4_decision_record.md) · 대시보드: [`plans/sprint4_decision_dashboard.html`](plans/sprint4_decision_dashboard.html)
> **결정 11건 전 항목 A안 확정** (`Sprint4 1A … 11A`). **WIP=1** — 아래는 백로그이며 착수 시 1건만 `[In Progress]`, 완료 시 보드에서 삭제(Vaporization).
> **공통 검증:** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets` (경고 0)

| ID | Task | 우선순위 | 대상 | 상태 |
|:---|:---|:---:|:---|:---:|
| `S4-1` | 정책·기준 SDD 확정 (Undo 단위·이력 깊이, Find 대상, G7 이탤릭) | 상 | `Documents/SDD_Sprint4_Editing_Experience.md` | ✅ Done |
| `S4-2` | 이탤릭 치환 제거 — 원문 무변형, Slint `font-italic` 위임 | 상 | [`editor_adapter.rs`](pgml_editor/src/editor_adapter.rs), [`italic_integrity_test.rs`](pgml_editor/tests/italic_integrity_test.rs) | ✅ Done |
| `S4-3` | 타이핑 디바운싱 — `DebounceState` 병합 + `slint::Timer` 150ms, `sync_document` 단일 경유 | 상 | [`handlers/mod.rs`](pgml_editor/src/handlers/mod.rs:25) | ✅ Done |
| `S4-4` | 네비게이션 캐시 — `raw_version` + `RenderCache`, `rendered_lines()` 공용 경로, 캐시 히트 시 파싱·렌더 생략 | 상 | [`handlers/mod.rs`](pgml_editor/src/handlers/mod.rs), [`handlers/edit.rs`](pgml_editor/src/handlers/edit.rs:25) | ✅ Done |
| `S4-5` | Undo/Redo 이력 — `History` 스냅샷(100) + 동일 라인 병합(500ms), 6계열 push 훅, Ctrl+Z/Ctrl+Shift+Z/Ctrl+Y 배선, 문서 열기·새 문서 시 이력 초기화 | 상 | [`handlers/history.rs`](pgml_editor/src/handlers/history.rs), [`handlers/mod.rs`](pgml_editor/src/handlers/mod.rs), [`editor.slint`](pgml_editor/ui/editor.slint:891) | ✅ Done (단위 8건) |
| `S4-6` | Find/Replace — `search.rs`(순환 조회·UTF-8 경계·개행 치환 가드) + 핸들러 3메서드 + `SearchBar` UI + Ctrl+F / Esc, 치환은 이력 1스텝 | 중 | [`handlers/search.rs`](pgml_editor/src/handlers/search.rs), [`editor.slint`](pgml_editor/ui/editor.slint:204) | ✅ Done (단위 8건) |
| `S4-7` | 회귀 테스트 및 검증 — 신규 25건 포함 전구간 통과, clippy `-D warnings` 경고 0 | 상 | `pgml_editor/tests/`, `pgml_editor/src/handlers/` | ✅ Done |

**순서:** `S4-1` → `S4-2` → `S4-3` → `S4-4` → `S4-5` → `S4-6` → `S4-7` (근거는 결정 기록 §3)

> **검증 상태(정직 기록):** S4-2~S4-7 은 `cargo build/test/clippy --workspace --all-targets` 전구간 통과(경고 0)로 검증됨 — pgml 61 · pgml_editor 84 · integration 10 · italic 3 · mock 3. 다만 **GUI 실행에 의한 실동작은 미검증**이다(표시 환경 부재): Ctrl+Z/Shift+Z 키 처리, Ctrl+F 로 여는 검색 바 레이아웃, 매치 선택 오프셋 적용, 디바운스 체감, 방향키 응답성이 여기에 해당한다. `refresh_model` 호출 카운터 검증도 GUI 없이는 불가하여, 디바운스·캐시·이력·검색은 규칙 단위 테스트로 불변식만 고정했다. → **`S4-8`(GUI 수동 검증)로 승계.**
>
> **S4-8 (사용자 수행 대기 · `[Carried]`)** — GUI 수동 검증. **항목 목록을 여기 복제하지 않는다** — 정본은 [`plans/manual_verification_ledger.json`](plans/manual_verification_ledger.json), 판정 도구는 [`plans/manual_verification_dashboard.html`](plans/manual_verification_dashboard.html) 이다(설계 원칙 1: 항목은 한 번만 쓴다 · 항목 수치는 대장 집계를 인용한다). 완료 선언의 근거는 [`plans/manual_verification_result.md`](plans/manual_verification_result.md) 스냅샷에 남긴다.

> **S4-8 실행 자료(제출 완료):** `Documents/Sprint4_GUI_Test_Scenarios.md` (**로컬 전용 · 저장소 미수록**) — 7개 스위트 47항목, 샘플 문서 3종, 구현 단계 식별 위험 W1~W5, 결함 보고 템플릿, 판정 요약 시트. **커밋본 실행 대장(SSOT)은 [`plans/manual_verification_ledger.json`](plans/manual_verification_ledger.json)** — Sprint 9 Track A v2 이관으로 `TS` 스위트 미매핑분까지 복원됐고 `gaps` 는 0 이다(항목 수치는 대장 집계를 인용한다). [`plans/manual_verification_dashboard.html`](plans/manual_verification_dashboard.html) 는 **v2 생성물**이다 — 대장에서 생성기(`S9A-5`)로 만들고, 손으로 편집하면 검사 4 가 실패한다(표현 정본은 [`plans/manual_verification_dashboard.template.html`](plans/manual_verification_dashboard.template.html)). **사용자 수행 대기.**

> **범위 제외(D11=A):** Sprint 3 SDD의 S3-5(내장 압축 CJK 폰트 + 라이선스 고지)는 이번 스프린트에서 착수하지 않는다. 잔여는 아래 `pgml-pdf-004`로 유지.

### 🔒 Sprint 4 마감 기록

> 회고: `Documents/Sprint4_Retrospective.md` (**로컬 전용 · 저장소 미수록**) · 마감 방식: **코드·테스트 기준 완료 / GUI 실동작 미검증 승계** · 커밋본 근거는 아래 판정 표와 [`plans/project_backlog.md`](plans/project_backlog.md)

| 항목 | 판정 |
|---|:--:|
| `S4-1`~`S4-7` | ✅ 완료 (`cargo build/test/clippy --workspace --all-targets` 통과, 경고 0) |
| `S4-8` GUI 수동 검증(항목 수치는 대장 집계 인용) | ⛔ **미수행 — Sprint 5와 분리된 백로그로 승계** (대장 SSOT: [`plans/manual_verification_ledger.json`](plans/manual_verification_ledger.json) · `S9A-3` 복원 후 `gaps` 0 · 원 시나리오는 로컬 전용 `Documents/Sprint4_GUI_Test_Scenarios.md`) |
| 검증 수치 | Sprint 4 종료 161 → L2 정합 후 169 통과, 회귀 0 |

**Sprint 4 = 종료(closed).** `S4-8`은 완료로 선언하지 않는다(검증 주체 = 사용자, 미검증 항목은 회고 §3에 열거).

---

## ✅ Sprint 5 — 표현 완성 (완료)

> 출처: [`plans/sprint_roadmap.md`](plans/sprint_roadmap.md:129) Sprint 5 · 결정 대시보드: [`plans/sprint5_decision_dashboard.html`](plans/sprint5_decision_dashboard.html) (Markdown 사본: [`plans/sprint5_decision_dashboard.md`](plans/sprint5_decision_dashboard.md))
> **확정(ADR-S5):** `Sprint5 D1=A D2=A` — `D1` 코어 `SpanData` 확장, `D2` Rust 사전 계산 래핑(`WrappedRow`). 나머지 4건(내보내기 배선, Markdown 정확성, UIRenderer 단일화, 표시 우선순위)은 A안 고정. 계약 원문: [`plans/sprint5_decision_record.md`](plans/sprint5_decision_record.md) · SDD: `Documents/SDD_Sprint5_Expression_Completeness.md` (**로컬 전용 · 저장소 미수록**, 커밋본 계약은 결정 기록이 정본)
> **WIP=1** — 아래는 백로그이며 착수 시 1건만 `[In Progress]`, 완료 시 보드에서 삭제(Vaporization).

| ID | Task | 우선순위 | 대상 | 상태 |
|:---|:---|:---:|:---|:---:|
| `S5-0` | Sprint 4 마감 기록 (회고 + 보드 전환) | 상 | `Documents/Sprint4_Retrospective.md` (로컬 전용 · 저장소 미수록) | ✅ Done |
| `S5-1` | ADR-S5 확정 + Sprint 5 SDD (`D1`/`D2` 동결) | 상 | [`sprint5_decision_record.md`](plans/sprint5_decision_record.md), `Documents/SDD_Sprint5_Expression_Completeness.md` (로컬 전용 · 저장소 미수록) | ✅ Done |
| `S5-2` | UIRenderer 단일 경로화 — AST-only 경로 삭제, `render_with_raw_lines` 단일 진입점 | 상 | [`ui_renderer.rs`](pgml_editor/src/ui_renderer.rs), [`ui/mod.rs`](pgml_editor/src/ui/mod.rs) | ✅ Done |
| `S5-3` | SpanData 계약 개정 (`highlight`/`footnote` + serde 기본값, 전파 5지점) | 상 | [`span.rs`](pgml/src/span.rs:7), [`editor_adapter.rs`](pgml_editor/src/editor_adapter.rs), [`types.slint`](pgml_editor/ui/types.slint:4) | ✅ Done |
| `S5-4` | 하이라이트(HL) UI — 배경 사각형 렌더(본문 + 표 셀) | 중 | [`editor.slint`](pgml_editor/ui/editor.slint:53), [`table.slint`](pgml_editor/ui/components/table.slint:212), [`theme.slint`](pgml_editor/ui/theme.slint:79) | ✅ Done |
| `S5-5` | 각주 참조 마커 UI — 상단첨자 근사 렌더(본문 + 표 셀) | 중 | [`editor.slint`](pgml_editor/ui/editor.slint:53), [`table.slint`](pgml_editor/ui/components/table.slint:212) | ✅ Done |
| `S5-6` | 미리보기 줄바꿈 (D2 결과 반영) — [`wrap.rs`](pgml_editor/src/wrap.rs) 사전 계산 + `PGMLWrappedRichLine` 행 배치 | 상 | [`wrap.rs`](pgml_editor/src/wrap.rs), [`editor_adapter.rs`](pgml_editor/src/editor_adapter.rs), [`editor.slint`](pgml_editor/ui/editor.slint:53) | ✅ Done (단위 7 + 어댑터 4) |
| `S5-7` | HTML/Markdown 내보내기 노출 (메뉴 + 콜백 + 핸들러) — `export_document()` 순수 코어 + 메뉴 2항목 | 상 | [`file.rs`](pgml_editor/src/handlers/file.rs), [`handlers/mod.rs`](pgml_editor/src/handlers/mod.rs), [`editor.slint`](pgml_editor/ui/editor.slint) | ✅ Done (단위 3) |
| `S5-8` | Markdown 정확성 — 각주 순번 라벨(`[^n]`/`[^n]:`), 최소 이스케이프, HL=`<mark>`·Color=`<span style>` | 중 | [`markdown_renderer.rs`](pgml_editor/src/markdown_renderer.rs) | ✅ Done (단위 6 신규) |
| `S5-9` | Sprint 5 검증 + 문서 동기화 | 상 | `docs/`, `Documents/` | ✅ Done |

**순서:** `S5-1` → `S5-2` → `S5-3` → (`S5-4`, `S5-5`) → `S5-6` → `S5-7` → `S5-8` → `S5-9`

> **삭제 우선 근거:** AST-only 경로는 운영 미사용(테스트 전용)이므로 계약 확장(`S5-3`) 전에 삭제해 수정면적을 줄인다.
> **Sprint 5 범위 제외:** `S4-8`(GUI 수동 검증)은 사용자 수행 항목이므로 Sprint 5 백로그와 분리해 유지한다.

### 🔒 Sprint 5 마감 기록

> 회고: `Documents/Sprint5_Retrospective.md` (**로컬 전용 · 저장소 미수록**) · 마감 방식: **코드·테스트 기준 완료 / GUI 실동작 미검증 승계**
>
> ⚠️ **링크 상태 정정(근본 원인 확정):** `Sprint4_Retrospective.md`·`Sprint5_Retrospective.md` 등이 저장소에 없는 이유는 **`Documents/` 가 [`.gitignore`](.gitignore:43) 로 커밋 제외된 로컬 전용 경로**이기 때문이다(디렉터리 부재가 아니라 규칙에 의한 제외). 따라서 본 보드에서 이 경로들은 **클릭 링크가 아닌 인라인 코드 + 로컬 전용 표기**로만 참조한다. Sprint 6 R-F 규칙(문서 배치 고정 + 마감 시 링크 점검)과 Sprint 8 이후 정본 배치(`plans/`)를 따르며, **커밋본 회고는 [`plans/sprint7_retrospective.md`](plans/sprint7_retrospective.md)·[`plans/sprint8_retrospective.md`](plans/sprint8_retrospective.md)** 이다. 내용을 추정해 채우지 않는다.

| 항목 | 판정 |
|---|:--:|
| `S5-1`~`S5-9` | ✅ 완료 (`cargo build/test/clippy --workspace --all-targets` 통과, 경고 0) |
| 검증 수치 | **191 테스트 통과**(pgml 71 · pgml_editor 100 · integration 10 · italic 3 · mock 3 · wrap_rows 4) — 기준선 172 → 순증 19건(wrap 7 · 어댑터 4 · 내보내기 3 · Markdown 5), 회귀 0 |
| GUI 실동작(래핑 폭·내보내기 메뉴·표 정렬·다중행 하이라이트) | ⛔ **미검증 — `S4-8` 수동 검증 목록에 승계** |

**Sprint 5 = 종료(closed).** GUI 항목은 완료로 선언하지 않는다(회고 §2에 열거).

---

## ✅ L2 명세 정합 수정 (완료) — 전 항목 A안

> **문제:** L1 게이트(`cargo build/test/clippy --workspace --all-targets`)는 161 통과 · 경고 0 으로 초록이었지만, L2(명세 정합)는 미검증 상태였다. 명세 SSOT([`docs/LANGUAGE_SPEC.md`](docs/LANGUAGE_SPEC.md), [`docs/API.md`](docs/API.md)) 조항을 공개 API로 직접 두드려 **위반 7건 / 정합 15조항**을 실측했다(측정은 `/tmp` 프로브 — 리포지토리 무오염).
>
> **결정:** [`plans/l2_spec_decision_record.md`](plans/l2_spec_decision_record.md) — 대시보드 [`plans/l2_spec_conformance_dashboard.html`](plans/l2_spec_conformance_dashboard.html) 제시 후 사용자 확정 **`L2 1A 2A 3A 4A 5A 6A 7A`** (전 항목 코드 수정, 명세 SSOT 유지). 명세 문구는 변경하지 않았다.
>
> **검증(정직 기록):** `cargo test --workspace --all-targets` **169 통과**(pgml 69 · pgml_editor 84 · integration 10 · italic 3 · mock 3), `cargo clippy --workspace --all-targets -- -D warnings` 경고 0. 초기 프로브 재실행으로 7건 전부 해소 확인 + 회귀 0(오류 5 variant 전트리거, G3 표 셀 3/2, G5 비정본 거부 유지). GUI 실동작은 미검증(S4-8 항목).

| ID | 위반 | 근거 조항 | 수정 | 회귀 테스트 |
|:---|:---|:---|:---|:---|
| `L2-1` | 코드 블록 내 백틱 이스케이프 소거 → 저장 시 원문 손실 | §1.3 G9, §2.8 | 코드 수집 루프의 백틱 분기 제거 | [`lexer l2_1`](pgml/src/lexer/mod.rs) |
| `L2-2` | 인라인 `[CD]` 오인식 → 문서 전체 `UnclosedTag` | §1.3 G1 | `is_line_start` 가드 + 리터럴 `Token::Text` | [`lexer l2_2`](pgml/src/lexer/mod.rs) |
| `L2-3` | 인라인 `[H2]` 헤더 승격 | §1.1 G1 | 동일 가드 + 리터럴 텍스트 | [`lexer l2_3`](pgml/src/lexer/mod.rs) |
| `L2-4` | 색상 대문자 정규화(`Named("RED")`), 테스트가 위반 고정 | §2.6 G8 | `normalize_color()` 소문자 정규화 + 기존 단언 정정 | [`lexer l2_4`](pgml/src/lexer/mod.rs) |
| `L2-5` | `[h1]` 제목 추출 실패, 전 줄 스캔 | API.md, §1.1 | `extract_title()` 문자열 규칙 → AST 첫 `Heading{1}` | [`lib l2_5`](pgml/src/lib.rs:36) |
| `L2-6` | 선행 공백 헤더의 유령 빈 Paragraph | §1.1 | 줄 선두 여백은 `SoftLineBreak` 미생성 | [`parser l2_6`](pgml/src/parser/mod.rs) |
| `L2-7` | 주석 라인의 잔여 공백 `InlineSpan` | §3 | `skip_comment_lines()` 선행 + 구분 공백 1회 | [`parser l2_7`](pgml/src/parser/block.rs:269) |

> **공통 전제 변경:** 태그류(`[H1]`/`[CD]`/`[TL]`)의 유효 조건을 명세대로 **"라인 시작(선행 공백 허용)"** 으로 통일했다(엄격 판정 → 논리적 줄 시작). 이로써 들여쓴 헤더·표 태그도 명세대로 인식된다.

---

## ✅ Sprint 6 — 문법 확장 및 불변식 고정 (완료 · 보드 카드 0)

> 출처: [`plans/sprint_roadmap.md`](plans/sprint_roadmap.md) Sprint 6 · **결정 기록(SSOT):** [`plans/sprint6_decision_record.md`](plans/sprint6_decision_record.md) · **분할 계약:** [`plans/sprint6_7_8_split_plan.md`](plans/sprint6_7_8_split_plan.md) · **상태 원장:** [`plans/project_backlog.md`](plans/project_backlog.md)
> **확정(ADR-S6):** `Sprint6 D1=A D2=A D3=A D4=A D5=A D6=A D7=B D8=B D9=A D10=A` — **D1 개정**(전체 7항목 → ADR 선행 + 코어 한정 + 7·8 분할), **D8=B**(Rust `tr()` + 로케일 JSON).
> **게이트 결과(실행 출력 기준):** `cargo build --workspace` 성공 · `cargo test --workspace` **209 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` 경고 0.
> **회고:** `Documents/Sprint6_Retrospective.md` (**로컬 전용 · 저장소 미수록**) — S6 결함 11건(F1~F11)이 초록 게이트 뒤에 남은 원인 분석과 규칙 승격(R-A~R-F) 포함. 커밋본 회고 형식 정본은 [`plans/sprint8_retrospective.md`](plans/sprint8_retrospective.md).
> **Vaporization 완료:** `S6-1`~`S6-4` 는 보드에서 제거되었고, 이력·게이트 수치는 [`plans/project_backlog.md`](plans/project_backlog.md) 원장이 정본이다.

**산출 요약**

| ID | 결과 |
|:--:|---|
| `S6-1` | 명세 §1.4·§1.5.1~§1.5.6 중첩 규칙 신설, 결정 기록 §6 구현 세부 부록(해석 고정) |
| `S6-2` | `Token::{UnorderedList, OrderedList, BlockQuote}{indent}`, `MAX_NEST_DEPTH=8`·탭 우선 깊이 산출, `parse_list`/`parse_blockquote` 재귀화 + 신규 테스트 11건 |
| `S6-3` | `ProcessedLine.indent_level`, list `raw_line_count` 재귀·DFS 평탄화(본문=첫 Paragraph), quote `depth+1`, `Theme.indent-step` Slint 전파 |
| `S6-4` | 실제 문법 픽스처 3종(중첩 목록/인용/혼합) + `nested_invariant_test` 7건 + `escape_html` 정책 명문화 |

> **미검증 항목:** GUI 시각 확인(들여쓰기 16px 렌더)은 사용자 수동 검증 대상이다(`F4`, `S4-8` 승계).

**Sprint 6 이관(비포함):**

| 이관 항목 | 목적지 |
|---|:--:|
| 직렬화기·포맷터(`R13`, `D4`·`D5`) · XDG(`D7=B`) · 자동 저장/복구(`R28`, `D9`) · `settings-opened` 배선(`R8` 부분) | Sprint 7 |
| 최근 문서·사이드바 패널(`R7`, `D6`) · i18n(`R26`, `D8=B`) · Slint 스모크(`R25`, `D10`) | Sprint 8 |
| `S4-8` GUI 수동 검증 | 사용자 수행(승계 유지, `F4`) |

> **S6~S7 준수 규칙:** 신규 사용자향 문자열 창작 금지(기존 한국어 문구 재사용). 불가피하면 `// i18n:S8` 마커로 S8 sweep 대상에 강제 포함한다.

---

## ✅ Sprint 6 후속 보완 (S6F) — 완료 · 보드 카드 0

> **계약(SSOT):** [`plans/sprint6_followup_decision_record.md`](plans/sprint6_followup_decision_record.md) · **계획·결함 인벤토리:** [`plans/sprint6_followup_plan.md`](plans/sprint6_followup_plan.md) · **대시보드(mockup):** [`plans/sprint6_followup_dashboard.html`](plans/sprint6_followup_dashboard.html)
> **확정 코드:** `S6F D1=A D2=A D3=A D4=B D5=A D6=B` (D1 은 **A 구현 + B 설계 보존** → 원장 `S6F-B` `[Carried]`)
> **게이트 결과(실행 출력 기준):** `cargo build --workspace` 성공 · `cargo test --workspace` **225 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0**
> **회고:** `Documents/Sprint6_Retrospective.md` (**로컬 전용 · 저장소 미수록** · S6 + S6F 통합 회고 · 마감 DoD 에 회고를 포함하는 R-E 규칙 신설)

**산출 요약**

| ID | 결과 |
|:--:|---|
| `S6F-0` | 실측 프로브(`.local_data/s6f_probe`, 리포 무수정) — F1·F4·F7·F8·F11 **확정**, F4 px 크기만 폰트 의존 미검증 |
| `S6F-1` | ADR-S6F 신설 + `docs/LANGUAGE_SPEC.md` §1.5.3(점프 정규화)·§1.5.4(중첩 허용 블록 한정)·§1.5.7(편집기 들여쓰기)·§1.5.8(표시 깊이·래핑 예산) + S5 §2.2-8 부록 |
| `S6F-2` | Slint 분기 우선순위 재정의(목록 ≻ 인용, F1) + `PGMLWrappedRichLine`/표/코드/HR `indent-level` 전파(F2·F3) + `ui/{code,table,misc}.rs` depth 전파 |
| `S6F-3` | `wrap_budget_for(80 − 2×indent, 하한 20)`(F4) + `code_raw_line_count` 점유 줄 수 정정(F11, 실패 테스트 선작성) |
| `S6F-4` | 신규 `indent_ops`(단위 9건) — Enter 승계·목록 탈출, Tab 선행 전용, Shift+Tab outdent, 병합 ws 제거, 목록·인용 탐색 예외 |
| `S6F-5` | 픽스처 2종(`sample_nested_quote_list`·`sample_nested_deep`) + `nested_invariant_test` 11건(F1 플래그·깊이 4·특수 블록 depth) |

> **미검증 항목:** 16px 시각 들여쓰기·표식 복구의 실제 화면 확인은 사용자 수동 검증 대상이다(`F4`, `S4-8` 승계).
> **이월:** `S6F-6`(D1=B 파서 확장)은 **미발생** — 설계는 계획서 §9 부록 + 원장 `S6F-B` `[Carried]`.

---

## ✅ Sprint 7 — 문서·설정 I/O 계층 (종료 · 보드 카드 0)

> **계약(SSOT):** [`plans/sprint7_decision_record.md`](plans/sprint7_decision_record.md) — `D-S7-1` 구조 왕복 / `D-S7-2` XDG·`.local_data` 경계 / `D-S7-3` 문자열 예외 4건 / `D-S7-4` 포맷 집합 및 코드·표 제외 / `D-S7-5` 문서 배치
> **경계:** [`plans/sprint6_7_8_split_plan.md`](plans/sprint6_7_8_split_plan.md:78) §4 · **원장:** [`plans/project_backlog.md`](plans/project_backlog.md) · **회고:** [`plans/sprint7_retrospective.md`](plans/sprint7_retrospective.md)
> **롤백:** 마일스톤 = 독립 커밋 경계. 되돌리기는 해당 커밋 revert 로만 성립해야 하며, 성립하지 않는 변경은 마일스톤에 넣지 않는다(결정 기록 §3).
> **WIP=1:** 아래에서 `[In Progress]` 는 **항상 1건**이다. 완료 시 행 삭제(Vaporization) + 원장 `[Done]`.

### 🔒 Sprint 7 마감 기록

> 마감 방식: **코드·테스트 기준 완료 / GUI 실동작 미검증 승계**

| 항목 | 판정 |
|---|:--:|
| `S7-0`~`S7-5b` (M0~M6) | ✅ 완료 — 보드 카드 전량 vaporize |
| 게이트(실측) | `build` 성공 · **334 passed / 0 failed** · clippy `-D warnings` **경고 0** |
| 테스트 증가 | 225 → **334** (+109) |
| callback 배선 감사 | 선언 **32** / 등록 **32** (1:1, 미등록 0) — 회고 §4 |
| `i18n:S8` 실측 | 마커 **7줄** / 문자열 **14개** (예외 #1 1 · #2 5 · #3 6 · #4 2) — 회고 §5 |
| GUI 실동작(복구 프롬프트·포맷 메뉴·설정 화면) | ⛔ **미검증 — `S4-8` 수동 검증 승계** (`F4`: 완료 선언은 사용자만) |

**Sprint 7 = 종료(closed).**

**✅ M1 완료(경로 계층) — 보드 카드 vaporize 완료**

| ID | 결과 | 게이트 |
|:--:|---|---|
| `S7-1a` | `paths.rs` 신설 — `PgmlPaths::resolve` 주입식 리졸버(오버라이드 → XDG → `$HOME` 파생 → `.local_data` 폴백), 파생 경로 6종 | lib 7 passed |
| `S7-1b` | `config.rs` XDG 이전 + 1회 마이그레이션(검증→복사→사본검증→표식, 실패 시 신 경로 미덮어쓰기·구 파일 보존) | 전체 238 passed / clippy 0 |

**✅ M2 완료(표 규칙 코어 승격) — 보드 카드 vaporize 완료**

| ID | 결과 | 게이트 |
|:--:|---|---|
| `S7-2a` | `pgml::serialize` 신설 — `TableNotation`/`TableTag`/`escape_cell`/`serialize_table`, 오류는 `SerializeError::CellContainsDelimiter{row,col,kind}` 로 타입화 | pgml serialize 10 passed |
| `S7-2b` | `table_editor` 위임화 — `escape_cell`·`open_tag` 중복 삭제, 별칭 판정 `TableTag::from_open_tag` 단일화, 한국어 문구는 표면에 유지 | 전체 248 passed / clippy 0 |

**✅ M3 완료(문서 직렬화기) — 보드 카드 vaporize 완료**

| ID | 결과 | 게이트 |
|:--:|---|---|
| `S7-2c` | `serialize_document`/`structural_eq` — 정본 표기 생성, 구조 왕복(런 병합·trim 투영) + 멱등. 픽스처 6종 왕복, 2종은 "인용 내부 블록" 손실 항목으로 멱등성만 검증. 손실 5종 `docs/API.md` 명문화 | 전체 262 passed / clippy 0 |

**✅ M4 완료(포맷 명령 `S7-3a`+`S7-3b`) — 보드 카드 vaporize 완료**

| ID | 결과 | 게이트 |
|:--:|---|---|
| `S7-3a` | `pgml::format` 신설 — 허용 4규칙·예외 2구간(여는/닫는 태그 라인 포함)·`trailing_ws_insensitive_eq` 포맷 전용 프로젝션. `normalize_newlines` 코어 승격 + 에디터 위임. 스트레스 픽스처 1종 | 전체 **281 passed / clippy 0** |
| `S7-3b` | [`handlers/format.rs`](pgml_editor/src/handlers/format.rs) 신설 — `format_lines()` 순수 판정 + `handle_format_document()`(변경 없음 = 이력·dirty 미승격 / 변경 = `push_history(None)` 문서 전체 1스텝). 메뉴 "Format Document"(`// i18n:S8`, §2.6 #1) + 토스트 2종(#4), 오버레이 190px → 278px | 전체 **287 passed / clippy 0** |

> **계약 해석 고정 2건(ADR-S7 §2.4 부록):** ① 규칙 2(후행 공백 제거)와 불변식 ①(`structural_eq`)은 문자 그대로 양립 불가 — 실측 후 사용자 확정 A안으로 **포맷 전용 후행공백 무시 프로젝션** 채택(`structural_eq` 본체 불변) ② 예외 구간은 태그 라인 포함(파서가 태그 뒤 공백을 본문/셀 내용으로 흡수).

**✅ M5 완료(`S7-4a`·`S7-4b`·`S7-4c`) — 보드 카드 vaporize 완료**

| ID | 결과 | 게이트 |
|:--:|---|---|
| `S7-4a` | [`autosave.rs`](pgml_editor/src/autosave.rs) 신설 — `AutosavePolicy`(idle 2초·최소 간격 5초) **순수 판정**(시계 역행은 기록 안 함 = 안전측) + `AutosaveStore` 스냅샷 쓰기(본문→메타 순서 고정)·읽기(메타 손상 시 본문만 복구)·삭제(멱등). 경로는 `PgmlPaths` 위임, 테스트는 `.local_data/s7_tests/` 격리. 원자적 쓰기 소비자 3번째 발생 → `fs_atomic` 단일화(설정·파일 저장은 위임만) | 전체 **307 passed / clippy 0** |
| `S7-4b` | [`startup.rs`](pgml_editor/src/startup.rs) 신설 — 시작 시퀀스 ①~⑥을 단계 함수로 분해(`resolve_paths`→`load_configuration`→`inspect_recovery`→`resolve_recovery`→`decide_document`→`apply_document_state`). **S8 삽입 지점 = `load_configuration` 직후 1곳**. 프롬프트는 `RecoveryPrompt` 트레이트 주입(rfd 는 [`main.rs`](pgml_editor/src/main.rs)) → 복구/폐기/**보류** 3분기를 GUI 없이 검증. 삭제 조건 3종을 `SnapshotDeleteTrigger` 로 열거 + [`delete_snapshot_on()`](pgml_editor/src/autosave.rs) 단일 수렴(① 저장·Save As 성공 ② 신규 문서 ③ 폐기), 복구 시 `is_dirty=true`·`document_path` 복원·**파일 쓰기 없음**. X(닫기)는 보류 = 스냅샷 보존 | 전체 **321 passed / clippy 0** (신규 14: `startup` 12 + `autosave` 2) |

> **M5 미검증:** 복구 프롬프트 **실표시**·강제 종료 후 재시작 시나리오는 GUI 수동 검증 대상이다(`S4-8` 승계). 대화상자는 `YesNoCancelCustom("복구","폐기","나중에")` 이며 백엔드가 커스텀 라벨을 무시하면 yes/no/cancel 로 폴백된다 — 판정 매핑은 동일하다.

| ID | 결과 | 게이트 |
|:--:|---|---|
| `S7-4c` | `AutosaveSchedule`(시각만 보관, `next_delay_ms` 로 **대기 시간까지 판정**) + 핸들러 배선(디바운스 통과 시 `arm_autosave`, 편집 시 `note_edit`, 문서 교체 시 `reset`) + **강제 종료 회귀 5건**. 설계 결함 `F5`(스로틀 구간 편집 미기록) 발견·수정 | 전체 **334 passed / clippy 0** |

**✅ M6 완료(`S7-5a`·`S7-5b`) — 보드 카드 vaporize 완료**

| ID | 결과 | 게이트 |
|:--:|---|---|
| `S7-5a` | `MainWindow.settings-opened` 신설 + `Sidebar` 인스턴스 배선 → `handle_settings_opened()` 가 디스크 prefs 재로드 후 `table-edit-mode` 갱신. `TableEditMode::to_index/from_index` 단일화. **callback 감사표: 선언 32/등록 32** | 전체 **334 passed / clippy 0** |
| `S7-5b` | `docs/API.md`(경로·설정·자동 저장/복구 절) · `docs/ARCHITECTURE.md`(I/O 계층) 동기화 + `i18n:S8` grep 실측 + 회고 [`sprint7_retrospective.md`](plans/sprint7_retrospective.md) | 전체 **334 passed / clippy 0** |

---

## ✅ Sprint 8 — UI 표면 완성 · 언어 정책 · UI 게이트 (완료)

> **계약(SSOT):** [`plans/sprint8_decision_record.md`](plans/sprint8_decision_record.md) — `D-S8-1` 최근 문서 경로(캐시) / `D-S8-2` `Strings` 단일 구조체 / `D-S8-3` ko·키원문 폴백 / `D-S8-4` en 1:1 대응 / `D-S8-5` GUI 하네스 미도입
> **경계:** [`plans/sprint6_7_8_split_plan.md`](plans/sprint6_7_8_split_plan.md:101) §5 · **원장:** [`plans/project_backlog.md`](plans/project_backlog.md) · **선행:** Sprint 7 종료(334 passed, 경고 0)
> **종료 게이트(실행 출력):** `cargo build --workspace` 성공 · `cargo test --workspace` **375 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` 경고 0.
> **회고(정본):** [`plans/sprint8_retrospective.md`](plans/sprint8_retrospective.md) — 결함 `F1`~`F6` 와 규칙 승격 `R-A`~`R-G` 포함.
> **Vaporization 완료:** `S8-0`~`S8-6` 은 보드에서 제거되었다. 상태 이력 정본은 원장이다.

| 마일스톤 | ID | Task | 게이트 | 상태 |
|:--:|:--:|---|:--:|:--:|
| `N0` | `S8-0` | ADR-S8 동결(권고 기본값 5건 확정) + 보드 시드 | 문서 링크 점검 | ✅ Done |
| `N1` | `S8-1` | 최근 문서 저장소(`recent.rs`) + Recent 패널(10건·중복 병합·클릭 열기) | 전체 게이트 | ✅ Done (344) |
| `N2` | `S8-2` | 사이드바 잔여 패널(Explorer/Guide/Cloud) — **미구현은 미구현으로 표시** | 전체 게이트 | ✅ Done (346) |
| `N3` | `S8-3` | i18n 코어(`tr()` + 로케일 JSON + `Strings` + `Preferences.language` + 폴백) | 전체 게이트 | ✅ Done (359) |
| `N4` | `S8-4` | 전량 치환 sweep + **잔존 영문 검사**(입력 = `i18n:S8` grep + 전량 문자열 조사) | 전체 게이트 | ✅ Done (371) |
| `N5` | `S8-5` | Slint 최소 스모크(모델 불변식·콜백 1:1·문자열 계약) | 전체 게이트 | ✅ Done (375) |
| `N6` | `S8-6` | 마감 — 게이트 전구간 · `docs/` i18n 절 동기화 · 회고 | 전체 게이트 | ✅ Done (375) |

> **미검증 예고:** 로케일 전환·Recent 클릭·패널 표시의 GUI 실동작은 `S4-8` 수동 검증으로 승계한다(완료 선언은 사용자만).

---

## ✅ Phase 6 — FormatFlags 단일 비트필드 전환 (완료 · ADR-003 확정)

> **계약 SSOT:** [`plans/adr003_formatflags_decision_record.md`](plans/adr003_formatflags_decision_record.md) — `F1=A F2=B F3=A F4=A F5=A F6=A F7=A` (사용자 승인)
> **검토 대시보드:** [`plans/adr003_formatflags_dashboard.html`](plans/adr003_formatflags_dashboard.html)
> **게이트(실행 출력):** `cargo build --workspace` 성공 · `cargo test --workspace` **397 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` 경고 0 (착수 전 389 → **+8**)

| ID | 결과 | 완료 기록 |
|:--:|---|---|
| `M0` | ✅ | 원격 `PGML` → `origin` 정규화 + `main` upstream 재설정 + 서버 HEAD 일치 검증 |
| `M1` | ✅ | ADR-003 확정 기록 신설 + `docs/API.md`(`FormatFlags` 절)·`MIGRATION_GUIDE.md`(v2.1 전환표)·`ARCHITECTURE.md`·`LANGUAGE_SPEC.md`(문법 불변 고지) 개정 |
| `M2` | ✅ | [`pgml/src/span.rs`](pgml/src/span.rs:7) — `FormatFlags(u8)`(수제 newtype, 의존성 0) + `SpanData.flags` + `SpanDataWire`(구 bool 5필드 수용, `flags` 우선) + 단위 5건 |
| `M3` | ✅ | [`pgml/src/parser/inline.rs`](pgml/src/parser/inline.rs:12) — `ActiveAttrs.flags` 단일화, `to_vec` 순서 `B→I→UL→CL→HL→C` 동결 |
| `M4` | ✅ | [`editor_adapter.rs`](pgml_editor/src/editor_adapter.rs:143)(`flags.bits()`) · [`wrap.rs`](pgml_editor/src/wrap.rs:71)(`same_style` 1항 축약) · 테스트 4종 갱신 |
| `M5` | ✅ | `types.slint`(SpanData 6필드 + `global FormatFlags` + `pure has()`) · `editor.slint`·`table.slint` 판정 9지점 · 표면 계약 테스트 3건 |
| `M6` | ✅ | 보드·원장 동기화 + 커밋 + FF 푸시 |

> **계약 정정 (M5 실측):** **Slint 에는 비트 AND(`&`) 연산자가 없다** — 파서가 `expected ')'` 로 거부하고, 바인딩에서 호출되는 함수는 `pure` 여야 한다. 따라서 표면 판정은 `FormatFlags.has(flags, bit)`(`flags mod (2·bit) >= bit`)로 구현하고 ADR §6.2 에 정정 기록했다.
> **미검증:** 서식 표시의 **시각 동일성**(이탤릭·밑줄·취소선·강조)은 GUI 육안 검증 대상 — `S4-8` 승계(`D-S8-5`).

---

## 📌 다음 착수 후보 — WIP=1

> 상세 설계는 [`plans/plan_suggested.md`](plans/plan_suggested.md)의 해당 절을 참조한다. 본 표는 상태 추적만 담당하며 상세를 복사하지 않는다.

| 순위 | ID | 작업 | 우선순위 | 근거 | 결정 |
|:--:|---|---|:--:|---|:--:|
| 0 | `pgml-pdf-004` (S3-5 잔여) | 내장 압축 CJK 폰트 폴백 + 라이선스 고지 — **✅ 구현 완료**(`381 passed / 0 failed`, build·clippy 경고 0) | P2 | D11=A 분리 확정 | 완료(`FontStatus::Embedded`) |
| — | `hotfix-perf-001` | 타이핑 디바운싱 → **Sprint 4 `S4-3`으로 승계**(별도 후보 아님) | P2 | [`sprint4_decision_record.md`](plans/sprint4_decision_record.md) | 승계 |
| 1 | `pgml-pdf-004` (S3-5 잔여) | 내장 압축 CJK 폰트 폴백 + 라이선스 고지 — 구 `hotfix-pdf-layout-001`의 폰트 축(래핑·표 그리드는 이미 구현) | P2 | D11=A 분리 확정 | ✅ 완료(동일 카드 · 중복 행) |
| 2 | `WS4` ([`plan_suggested.md`](plans/plan_suggested.md:592) §10 12~13) | 선택 서식 앵커 결선 — **✅ 구현 완료**(385 passed / 0 failed · build·clippy 경고 0) | P1 | §4.3 최종 순위 3위(S2·빈도 상·원본 변조) | 완료(육안 검증은 `S4-8` 승계) |
| 3 | §10 #19 가상 행 높이 · #20 표시 전용 변환 | 픽셀 추정(`idx * 32`)·고정 더미 제거 → **행 인덱스 창** + 자리표시자 토큰 파생 · `parse_color_to_slint()` 표시 전용 계약 명시 — **✅ 구현 완료**(389 passed / 0 failed · build·clippy 경고 0) | P2 | §4.3 12위 | 완료(스크롤 육안 비교는 `S4-8` 승계) |
| 4 | `pgml-refactor-5-3` | lexer 모듈 분리(`lexer/{table,code,list,inline,tests}.rs`) — `mod.rs`는 토큰 정의·상태·디스패치만 보유 — **✅ 구현 완료**(397 passed / 0 failed · build·clippy 경고 0) | 상 | `phase5_tasks_2_to_5_plan` Task 5-3 | 완료 ✅ |
| 5 | `pgml-formatflags-000~004` | Phase 6 FormatFlags(ADR-003) · `WS6-2`(Synthetic Oblique) 단일화 — **✅ 구현 완료**(397 passed / 0 failed · build·clippy 경고 0) | 상 | `adr003_formatflags_decision_record` | 완료(`OBLIQUE` 비트 예약 · 시각 확인은 `S4-8` 승계) |

**Phase 6(FormatFlags)와의 관계:** `pgml-formatflags-000`(Unicode Italic 제거)은 ADR-004 G7로 방향이 확정되어 `WS6-2`로 흡수한다. Phase 6의 나머지 4건은 별도 ADR-003 범위로 유지한다.
