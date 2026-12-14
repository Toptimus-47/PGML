# Phase 5 — Task 5-2 ~ 5-5 통합 계획

> 모든 Task는 **병렬 진행 가능** (상호 의존성 없음)
> 완료 기준: `cargo check` (경고 0) + `cargo test` (전체 통과)

---

## Task 5-2: `src/parser/renderer.rs` (856줄) → 구조체 + 레거시 분리

### 현재 구조
```
renderer.rs (856줄)
├── SpanData 구조체          (L3-12)   ← 모든 렌더러에서 사용
├── CellData 구조체          (L14-19)  ← 모든 렌더러에서 사용
├── escape_html() 함수       (L21-32)  ← html_renderer에서 사용
├── is_valid_html_color()    (L34-45)  ← html_renderer에서 사용
├── ProcessedLine 구조체     (L47-67)  ← 모든 렌더러에서 사용
├── convert_pgml_to_rich_text_by_lines()  (L69~) ← 레거시, DO NOT MODIFY
└── 테스트 모듈
```

### 대상 구조
```
parser/
├── span.rs                  (신규, ~80줄)
│   ├── SpanData
│   ├── CellData
│   ├── ProcessedLine
│   ├── escape_html()
│   └── is_valid_html_color()
├── legacy_renderer.rs       (신규, ~770줄)
│   ├── convert_pgml_to_rich_text_by_lines()
│   └── #[cfg(test)] tests
├── renderer.rs              (변경, ~10줄)
│   └── pub use ... re-export only
├── ui_renderer.rs           (변경 없음 — import 경로 동일)
└── html_renderer.rs         (변경 없음 — import 경로 동일)
```

### 상세 작업
1. `parser/span.rs` 생성
   - `SpanData`, `CellData`, `ProcessedLine` 구조체 이동
   - `escape_html()`, `is_valid_html_color()` 함수 이동
   - `pub use`로 외부에 노출
2. `parser/legacy_renderer.rs` 생성
   - `convert_pgml_to_rich_text_by_lines()` 함수 + 관련 헬퍼 함수 이동
   - `use` 구문 정리
   - `#[cfg(test)]` 테스트 모듈 이동
3. `renderer.rs` 수정
   - 원본 내용 삭제
   - `pub use crate::parser::span::*;` + `pub use crate::parser::legacy_renderer::*;` 만 유지
4. `ui_renderer.rs` import 변경
   - `use crate::parser::renderer::{...}` → `use crate::parser::span::{...}` (ui/* 모듈 포함)
5. `html_renderer.rs` import 변경
   - `use crate::parser::renderer::{escape_html, is_valid_html_color}` → `use crate::parser::span::{...}`
6. `editor_adapter.rs` import 변경
   - `use pgml_editor::parser::renderer::ProcessedLine` → `use pgml_editor::parser::span::ProcessedLine`
7. 빌드/테스트 검증

### 영향 파일
| 파일 | 변경 유형 |
|------|----------|
| `src/parser/span.rs` | **신규** |
| `src/parser/legacy_renderer.rs` | **신규** |
| `src/parser/renderer.rs` | 수정 (re-export) |
| `src/parser/ui_renderer.rs` | import 경로 변경 |
| `src/parser/ui/*.rs` (heading.rs 등 6개) | import 경로 변경 |
| `src/parser/mod.rs` | `pub mod span; pub mod legacy_renderer;` 추가 |
| `src/html_renderer.rs` | import 경로 변경 |
| `src/editor_adapter.rs` | import 경로 변경 |

---

## Task 5-3: `src/parser/lexer.rs` (809줄) → 토큰화 로직 모듈화

> **✅ 구현 완료 (`pgml-refactor-5-3`, 실측 기준)**
> - 실제 대상은 `pgml/src/lexer/mod.rs` **1099줄**로 커져 있었다(아래 구조 설명은 계획 시점의 809줄 기준 — 이력 보존).
> - 결과: `lexer/{mod 322 · table 144 · code 80 · list 66 · inline 397 · tests 347}.rs` = 1356줄.
>   `mod.rs`는 토큰 정의·`Lexer` 상태·`tokenize()` 루프·판정 순서 디스패치(`parse_tag`)만 보유하고,
>   영역별 인식은 하위 모듈이 담당한다. **하위 모듈은 `mod`(비공개)이며 `pub use` 허브는 불필요**했다 —
>   `Token`/`SpanAttr`/`ColorVal`/`Lexer` 가 처음부터 `mod.rs` 에 있었기 때문이다(§"중요: 기존 import 호환성" 충족).
> - 계획 대비 차이: ①계획서의 `lexer.rs`(re-export shim)는 만들지 않았다(이미 `lexer/` 디렉터리 모듈이 정본). ②표 태그 술어를 주 경로와 WYSIWYG 복원 경로가 **공유**하도록 통합(N2 재발 경로 제거). ③테스트는 성격상 `lexer/tests.rs` 로 분리.
> - 게이트: `cargo build --workspace` 성공 · `cargo test --workspace` **397 passed / 0 failed**(착수 전 동일) · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0**.
> - **미검증:** `cargo fmt --all -- --check` 는 착수 전부터 실패(전역 276 diffs) — 이번 작업으로 새 실패 없음. 토큰 스트림 바이트 단위 차분 비교도 미수행(등가성 근거: 기계적 이동 + 397 테스트 + 판정 순서 보존).

### 현재 구조
```
lexer.rs (809줄)
├── Token enum (9 variants) — L12~
├── SpanAttr enum (9 variants)
├── ColorVal enum (4 variants)
├── Lexer struct
├── impl Lexer { tokenize() } — 메인 루프
├── 헬퍼 함수들 (테이블/코드블록/리스트/인용문 토큰화)
└── #[cfg(test)] tests
```

### 대상 구조
```
parser/
├── lexer/
│   ├── mod.rs              (신규, ~120줄)
│   │   ├── Token, SpanAttr, ColorVal enum
│   │   ├── Lexer struct
│   │   └── pub fn tokenize()
│   ├── table.rs            (신규, ~150줄) — 테이블 관련 토큰화
│   ├── code.rs             (신규, ~100줄) — 코드블록 관련 토큰화
│   ├── list.rs             (신규, ~100줄) — 리스트 관련 토큰화
│   └── inline.rs           (신규, ~200줄) — 인라인 스타일/컬러 토큰화
├── lexer.rs                (변경, ~10줄)
│   └── pub use crate::parser::lexer::*;
```

### 상세 작업
1. `parser/lexer/mod.rs` 생성
   - `Token`, `SpanAttr`, `ColorVal` enum 이동
   - `Lexer` struct + 핵심 필드 이동
   - `tokenize()` 메서드 시그니처만 유지 (내부는 sub-module 호출)
2. `parser/lexer/table.rs` 생성
   - `[TBL]`, `[TL]`, `[/TBL]`, `[TC]` 관련 토큰화 로직 이동
3. `parser/lexer/code.rs` 생성
   - `[CD]`, `[/CD]` 관련 토큰화 로직 이동
4. `parser/lexer/list.rs` 생성
   - `- `, `#. ` 리스트 감지 로직 이동
5. `parser/lexer/inline.rs` 생성
   - `[B]`, `[I]`, `[U]`, `[S]`, `[C=...]`, `[HL]`, `[L=...]` 등 인라인 스타일 파싱
   - `[/TC]` 닫는 태그 처리
   - `ColorVal` 파싱
6. `parser/mod.rs` 수정: `pub mod lexer;` 유지 (기존)

### 중요: 기존 import 호환성
- `use crate::parser::lexer::{Token, SpanAttr, ColorVal}` — `lexer/mod.rs`에서 모두 `pub use` 하면 **변경 없음**
- `use crate::parser::lexer::Lexer` — `lexer/mod.rs`에 `Lexer`가 있으면 **변경 없음**

---

## Task 5-4: `src/parser/token_parser.rs` (801줄) → AST 변환 로직 분리

### 현재 구조
```
token_parser.rs (801줄)
├── Parser struct
├── pub fn parse() → Document
├── 블록 파싱 (헤더, 문단, 코드블록 등)
├── Paragraph 병합 로직
├── List 병합 로직
├── BlockQuote 병합 로직
├── 인라인 스타일 처리
├── 테이블 빌드
└── #[cfg(test)] tests
```

### 대상 구조
```
parser/
├── token_parser/
│   ├── mod.rs              (신규, ~150줄) — Parser struct + pub fn parse()
│   ├── blocks.rs           (신규, ~200줄) — 개별 블록 파싱 (Heading, Code, HR, Table, Footnote)
│   ├── merge.rs            (신규, ~200줄) — Paragraph/List/BlockQuote 병합 로직
│   └── inline.rs           (신규, ~150줄) — 인라인 스타일 AST 변환
├── token_parser.rs         (변경, ~10줄)
│   └── pub use crate::parser::token_parser::*;
```

### 상세 작업
1. `parser/token_parser/mod.rs` 생성
   - `Parser` struct + `parse()` 메서드 (메인 진입점)
   - 각 하위 모듈 호출
2. `parser/token_parser/blocks.rs` 생성
   - `parse_heading()`, `parse_code_block()`, `parse_horizontal_rule()`
   - `parse_table()`, `build_table_row()`
   - `parse_footnote()`
3. `parser/token_parser/merge.rs` 생성
   - `merge_paragraphs()` — 연속 Paragraph 블록 병합
   - `merge_list_items()` — 연속 List 블록 병합
   - `wrap_in_blockquote()` — BlockQuote 감지/중첩
4. `parser/token_parser/inline.rs` 생성
   - `parse_inline_spans()` — Token 리스트 → InlineSpan 리스트
   - `collect_inline_run()` — 기존 함수 이동
5. `parser/mod.rs` 수정: `pub mod token_parser;` 유지

---

## Task 5-5: `src/editor_handlers.rs` (567줄) → 핸들러 카테고리 분리

### 현재 구조
```
editor_handlers.rs (567줄)
├── EditorHandlers struct      (L23-28)
├── impl EditorHandlers { new(), refresh_model(), sync_document() }  (L30-89)
├── fn handle_line_edited()    (L93-108)
├── fn handle_line_navigation() (L110-141)
├── fn handle_insert_tab()     (L143-163)
├── fn apply_tag()             (L165-207)
├── fn handle_table_cell_edited() 등 테이블 6개   (L209-305)
├── fn handle_new/open/save/save_as/export_pdf  (L310-458)
├── fn handle_split/merge_line (L460-511)
├── fn register_callbacks()    (L516-624)
└── fn handle_close_requested  (L627-630)
```

### 대상 구조
```
src/
├── handlers/
│   ├── mod.rs               (신규, ~80줄)
│   │   ├── EditorHandlers struct (기존과 동일)
│   │   ├── pub fn new(), refresh_model(), sync_document()
│   │   └── pub fn register_callbacks(), handle_close_requested()
│   ├── edit.rs               (신규, ~120줄)
│   │   ├── handle_line_edited(), handle_line_navigation()
│   │   ├── handle_insert_tab(), apply_tag()
│   │   └── handle_split_line(), handle_merge_line()
│   ├── file.rs               (신규, ~150줄)
│   │   ├── handle_new_document(), handle_open_file()
│   │   ├── handle_save(), handle_save_as()
│   │   └── handle_export_pdf()
│   └── table.rs              (신규, ~100줄)
│       ├── handle_table_cell_edited(), handle_table_title_edited()
│       ├── handle_table_row_added(), handle_table_col_added()
│       ├── handle_table_delete(), handle_insert_table()
│       └── confirm_save_if_dirty() — 파일/테이블 공용
├── editor_handlers.rs        (변경, ~10줄)
│   └── pub use crate::handlers::EditorHandlers;
└── main.rs                   (변경 없음 — mod editor_handlers 유지)
```

### 상세 작업
1. `src/handlers/mod.rs` 생성
   - `EditorHandlers` 구조체 정의 (기존과 동일)
   - `new()`, `refresh_model()`, `sync_document()` — 모델 관리 로직
   - `register_callbacks()` — 모든 콜백 등록
   - `handle_close_requested()` — 창 닫기 처리
2. `src/handlers/edit.rs` 생성
   - `handle_line_edited()`, `handle_line_navigation()`
   - `handle_insert_tab()`, `apply_tag()`
   - `handle_split_line()`, `handle_merge_line()`
   - `is_dirty` 플래그 관리
3. `src/handlers/file.rs` 생성
   - `handle_new_document()`, `handle_open_file()`
   - `handle_save()`, `handle_save_as()`
   - `handle_export_pdf()`
4. `src/handlers/table.rs` 생성
   - `handle_table_cell_edited()`, `handle_table_title_edited()`
   - `handle_table_row_added()`, `handle_table_col_added()`
   - `handle_table_delete()`, `handle_insert_table()`
   - `confirm_save_if_dirty()` — 공용 저장 확인 로직
5. `editor_handlers.rs` → re-export만 유지
6. `main.rs`: `mod editor_handlers;` 유지 (re-export 통해 호환)

### 주의사항
- `EditorHandlers` 구조체는 `Rc<Self>` 패턴 사용 — 공유 상태 관리 필요
- `register_callbacks()`는 모든 핸들러를 한 곳에서 등록하므로 `mod.rs`에 유지
- `is_dirty` 플래그는 `mod.rs`에서 관리, edit/file/table에서 접근 가능해야 함

---

## 병렬 실행 전략

```
Timeline:
Task 5-2 ─────────────────►  (span.rs → renderer.rs re-export)
                                ├── 5-2 완료 후: ui_renderer.rs import 변경
                                └── 다른 Task와 충돌 없음

Task 5-3 ─────────────────►  (lexer.rs → lexer/ 모듈)
                                └── 5-2와 완전 독립

Task 5-4 ─────────────────►  (token_parser.rs 분리)
                                └── 5-2, 5-3과 완전 독립

Task 5-5 ─────────────────►  (editor_handlers.rs 분리)
                                └── 5-2, 5-3, 5-4와 완전 독립
```

실행 순서는 자유. 단, 각 Task 완료 후 `cargo test`로 **94개 전체 통과** 확인 필요.
