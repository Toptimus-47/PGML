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

## Crate Layout (2-Crate Workspace)

`pgml_editor`는 순수 파서 라이브러리 `pgml`에 의존한다. UI 의존성(Slint, printpdf 등)은 `pgml_editor`에만 존재한다.

```
PGML_Editor/ (workspace, resolver = "2")
├── pgml/                    (순수 파서 코어 라이브러리 — UI 의존성 없음)
│   ├── lib.rs               (pub: parse_pgml, parse_pgml_with_title, Renderer trait)
│   ├── ast.rs               (Document, Block, BlockType, InlineSpan)
│   ├── lexer/mod.rs         (Token, SpanAttr, ColorVal, Lexer · 영역별 하위 모듈 디스패치)
│   ├── lexer/table.rs       (표 태그 — 주 경로 + WYSIWYG 복원 경로 · 판정 술어 공용)
│   ├── lexer/code.rs        (코드 블록 리터럴 본문)
│   ├── lexer/list.rs        (목록·인용 표식 + 들여쓰기 깊이)
│   ├── lexer/inline.rs      (인라인 span·색상·텍스트 수집·백틱 이스케이프)
│   ├── parser/              (mod.rs: parse(); block.rs, inline.rs)
│   ├── span.rs              (SpanData + FormatFlags, CellData, escape_html, is_valid_html_color)
│   ├── error.rs             (ParseError, RenderError)
│   ├── serialize/           (S7 — 정본 표기 생성기: mod.rs, document.rs, table.rs)
│   ├── format.rs            (S7 — 라인 기반 보수적 정규화 + 포맷 전용 구조 비교)
│   └── renderer.rs          (re-export hub)
└── pgml_editor/             (Slint 데스크톱 에디터 — lib + binary)
    ├── lib.rs               (slint::include_modules! + 모듈 선언)
    ├── main.rs              (binary entry: 시작 시퀀스 ⑥ + rfd 복구 프롬프트 + close-requested)
    ├── paths.rs             (S7 — PgmlPaths: XDG/오버라이드 주입식 순수 리졸버)
    ├── config.rs            (Preferences, TableEditMode ↔ Slint 인덱스, XDG 1회 마이그레이션)
    ├── fs_atomic.rs         (원자적 쓰기 단일 구현 — 설정·파일 저장·자동 저장 공용)
    ├── autosave.rs          (S7 — AutosavePolicy/Schedule 판정 + AutosaveStore I/O + 삭제 트리거 3종)
    ├── startup.rs           (S7 — 시작 시퀀스 ①~⑥ 단계 함수 + RecoveryPrompt 주입)
    ├── ui_renderer.rs       (UIRenderer: Document → Vec<ProcessedLine>)
    ├── ui/                  (heading, list, table, code, quote, misc)
    ├── process_line.rs      (ProcessedLine)
    ├── html_renderer.rs     (HtmlRenderer: Document → String)
    ├── markdown_renderer.rs (MarkdownRenderer: Document → String)
    ├── pdf_renderer.rs      (PdfRenderer: Document → Vec<u8> · 래핑/표 그리드/폰트 진단/내장 폰트 폴백)
    ├── editor_adapter.rs    (ProcessedLine → Slint LineData Model, wrapped-rows·indent-level 포함)
    ├── wrap.rs              (사전 계산 래핑: WrappedRow, wrap_spans, wrap_budget_for — ADR-S5 D2=A · ADR-S6F §3.2)
    ├── indent_ops.rs        (중첩 편집 순수 헬퍼: Enter 승계·목록 탈출·Tab/outdent·병합·탐색 — ADR-S6F §3.3)
    ├── i18n/                (S8 — mod.rs: Locale·Catalog·tr/tr_fmt 폴백 / catalog.rs: KEYS 정본 + Strings 매핑)
    ├── recent.rs            (S8 — RecentStore: 최근 문서 목록 저장·중복 병합·상한)
    ├── handlers/            (mod, edit, file, format, table, history, search)
    ├── legacy_renderer.rs   (레거시 토큰 기반 렌더러 — DO NOT MODIFY)
    ├── table_editor.rs      (TableEditViewModel — 표 규칙은 `pgml::serialize` 로 위임)
    └── ui/editor.slint      (표면 + `settings-opened` 등 Rust 콜백 계약)
```

### PDF 파이프라인 (Sprint 3 — `pdf_renderer.rs`)

단일 경로: `Document` → `block_to_pdf_lines`(`PdfLine`/`PdfRun` 런 운반 + UPM 래핑) → `Op` 목록 → `Vec<u8>`.

- **레이아웃:** `CONTENT_WIDTH_MM`(170mm) 초과 시 단어/음절 경계 자동 래핑, 표는 열 폭 합이
  가용폭과 같은 `col_widths_mm` 로 **열별 x 좌표** 드로잉(탭 조인 금지).
- **폰트 진단:** `FontStatus::{External, Embedded, FallbackBuiltin}` — 무음 폴백을 없애고
  토스트로 표면화한다. 기본 폴백은 **내장 나눔고딕**(`assets/fonts/*.ttf.xz` → `lzma-rs` 메모리 해제)이며
  시스템 폰트가 전무한 환경에서도 한글이 깨지지 않는다.
- **불변식:** 내장 자산 해제는 export 시점·시스템 폰트 부재 시에만 수행(**Lazy**),
  디스크에 임시파일을 포함한 파일을 만들지 않는다(**no-disk**). 해제 결과는 프로세스
  수명 메모리 캐시만 사용한다.
- **라이선스 고지:** 산출물 PDF `Info` dict(`Producer`/`Creator`/`Subject`/`Keywords`) +
  앱 About 오버레이 + 저장소 루트 [`THIRD_PARTY_NOTICES`](../THIRD_PARTY_NOTICES)(OFL 1.1 전문).

### I/O 계층 (Sprint 7 — ADR-S7)

UI 표면 신설 없이 문서·설정·세션을 다루는 계층. **경로 정책 → 설정 → 자동 저장 → 시작 시퀀스** 순으로 의존한다.

```
PgmlPaths (paths.rs)                 ← 경로 해석 유일 지점 (XDG / PGML_*_DIR / .local_data)
   ├── config.rs      (prefs 읽기·쓰기 + 구 경로 1회 마이그레이션)
   ├── autosave.rs    (스냅샷 본문·메타 쓰기/읽기/삭제 + idle/스로틀 판정)
   └── startup.rs     (① 경로 → ② 설정 → ③ 스냅샷 검사 → ④ 복구/폐기 → ⑤ 문서 결정)
                        ↑ S8 로케일 로드 삽입 지점 = ② 직후 1곳
```

- **직렬화(`pgml::serialize`) = 정본 표기 생성기**, **포맷(`pgml::format`) = 원문 보존 정규화기** — 역할을 분리한다(표기 보존이 필요한 경로는 직렬화기를 쓰지 않는다).
- 원자적 쓰기 소비자가 3곳(설정·파일 저장·자동 저장)이라 `fs_atomic` 으로 단일화했다.
- 판정 함수(`should_snapshot`·`next_delay_ms`·`PgmlPaths::resolve`)는 **시간·환경을 인자로 주입**받는 순수 함수다 — GUI 없이 불변식을 테스트로 고정한다.

### 표면 라벨 계층 (Sprint 8 — ADR-S8 §2.2)

```
assets/locales/{ko,en}.json         ← 문구 정본(89 키, 1:1)
   │
i18n/catalog.rs (KEYS / SLINT_KEYS / RUST_ONLY_KEYS)
   ├── build()  ──→ MainWindow.strings : Strings   (표면 58 라벨 — Slint 는 이 구조체 하나만 받는다)
   └── tr/tr_fmt ──→ EditorHandlers.locale         (Rust 토스트·대화상자 31 문구)
```

- **단일 표면 속성:** 개별 `string` 속성을 수십 개 주입하면 `editor.slint` 가 비대해지고 키 추가마다 3곳을 고쳐야 한다. 표면은 `Strings` **하나**만 받는다.
- **두 계층 분리의 근거:** Rust 동적 문구에 Slint 필드를 만들면 아무도 읽지 않는 죽은 필드가 된다. `SLINT_KEYS + RUST_ONLY_KEYS = KEYS` 를 테스트로 고정해 경계가 흐려지지 않게 한다.
- **폴백:** ① 로케일 값 → ② 내장 ko → ③ 키 원문. 빈 라벨은 존재하지 않는다. 로딩 실패는 내장 ko + 사유 토스트로 처리한다.
- **강제 수단:** `i18n_sweep_test.rs` 가 `.slint` 파일을 스캔해 하드코딩 라벨을 0 으로 만든다. 문자열 목록을 사람이 관리하지 않는다(반드시 낡는다).

의존성 방향: `pgml_editor` → `pgml` (단방향). `pgml`은 애플리케이션/UI를 전혀 알지 못한다.

## Data Flow

1. **Source text** (raw lines) → join with `\n`
2. **`parse_pgml()`** → Lexer tokenizes → Parser builds AST `Document`
3. **`Renderer::render(&doc)`** → Output (ProcessedLine / HTML / MD / PDF)
4. **`wrap::wrap_spans()`** (UI only, 파생) → 시각 행 목록. 논리 라인 수는 바꾸지 않는다(줄 번호/캐럿 매핑 보존)
5. **`editor_adapter::document_to_line_model()`** (UI only) → Slint `VecModel<LineData>` (`spans` = 논리 원본, `wrapped-rows` = 시각 행)

## Key Design Decisions

- **AST-first**: All renderers consume AST, not raw tokens
- **Renderer trait**: Common interface enables uniform API
- **Crate separation**: pure parser core (`pgml`) vs UI app (`pgml_editor`); core has no UI deps
- **Legacy isolation**: Original token-based `legacy_renderer.rs` is preserved. The legacy string-based PDF exporter was removed in S3-1; PDF export now uses the AST `PdfRenderer` path
- **Pre-computed wrapping (S5-6)**: 행 분할은 Rust(`wrap.rs`)가 문자 셀 폭으로 계산하고 Slint 는 행별 `HorizontalLayout` 배치만 한다 — 혼합 서식 스타일 손실 없이 오버플로를 제거한다
- **Single export pipeline (S5-7)**: `export_document()` 가 파싱·렌더·실패 정책을 한 곳에서 담당하고, 핸들러 3종(PDF/HTML/Markdown)은 대화상자·토스트만 담당한다
- **Nested rendering & editing (S6 · S6F)**: 깊이는 AST 필드 없이 구조에서 파생되어 `ProcessedLine.indent_level` → Slint `indent-level`(×16px)로만 표시된다(텍스트 무변형, ADR-004 G7). 인용 속 목록은 **목록 표식이 우선**하며(`is_blockquote` + list 플래그 공존), 래핑 예산은 `80 − 2×indent`(하한 20), 편집 규칙(Enter 승계·목록 탈출·Shift+Tab outdent)은 `indent_ops` 순수 함수로 고정된다 — ADR-S6 §2.2 / ADR-S6F §3.1~§3.4
- **Single bitfield for inline formatting (ADR-003)**: 서식 5종(B/I/U/CL/HL)은 `FormatFlags(u8)` 하나로 표현된다. bool 필드 5개는 제거되었고(`F6=A`) 접근자 병행도 없다 — 두 표현 공존 금지. 비트 값은 영구 고정이며(`F1`), `!`(Not) 연산자는 제공하지 않는다(해제는 `remove()` 단일 경로). 색·각주는 비트가 아닌 별도 필드다. 전파 경로: `SpanData.flags.bits()` → Slint `SpanData.flags: int` → `(flags & FormatFlags.<name>) != 0` (표면 숫자 리터럴 마스킹 금지). 구 JSON 은 읽기 전용으로 수용한다(`F3=A`, `SpanDataWire`)
- **Encapsulation**: Types stay in their modules; `pgml::renderer` is a re-export hub only
- **i18n single table (S8)**: End-user facing labels live only in `assets/locales/{ko,en}.json`. The Slint surface receives one `Strings` struct; Rust-built toasts/dialogs use `tr`/`tr_fmt`. Hardcoded surface literals are a **test failure**, not a review comment
- **Technical comments**: Internal docs use English

## Document Directory Policy

Documentation is split by role:

- `Documents/` — rule-mandated SSOT for SDD/specs and the runtime start document (`PGML_Specification.PGML`); **git-ignored (local only)**, see [`.gitignore`](../.gitignore:43). It is **absent in a fresh clone**, so committed documents must never link into it as if it were part of the repository.
- `docs/` — committed API/architecture docs only (`API.md`, `ARCHITECTURE.md`, `LANGUAGE_SPEC.md`, `MIGRATION_GUIDE.md`).
- `plans/` — committed decision records (ADR), retrospectives and the status ledger (`project_backlog.md`). This is the resolvable replacement for anything formerly referenced under `Documents/`.

**Link hygiene rule:** a committed markdown file must not use a clickable link to a git-ignored path (`Documents/`, `.ai/`, `.local_data/`). Reference such paths as inline code plus the local-only marker, and link the resolvable committed equivalent (`docs/` or `plans/`) instead. Canonical statement: [`plans/project_backlog.md`](../plans/project_backlog.md) ledger operating rule 5.

The startup document falls back to the committed embedded asset `pgml_editor/assets/welcome.pgml` when `Documents/` is absent, surfacing a toast instead of silently starting empty.
