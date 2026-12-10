# PGML Core API Reference

> Version: 2.0 (AST 기반 리팩토링)
>
> **크레이트 구성:** 순수 파서 API(`parse_pgml`, `Renderer`, AST 타입, 에러)는 `pgml` 크레이트에 있습니다.
> UI/렌더러 구현(`UIRenderer`, `HtmlRenderer`, `MarkdownRenderer`, `PdfRenderer`)은 `pgml_editor` 크레이트에 있습니다.

## Public Functions

### `parse_pgml(source: &str) -> Result<Document, ParseError>`

PGML 소스 문자열을 AST `Document`로 파싱합니다.

문서 제목은 소스 첫 줄의 `[H1]` 헤더에서 자동 추출됩니다.

```rust
use pgml::parse_pgml;

let doc = parse_pgml("[H1] My Document\n\nContent")?;
assert_eq!(doc.metadata.title, "My Document");
```

### `parse_pgml_with_title(source: &str, title: &str) -> Result<Document, ParseError>`

PGML 소스를 파싱하되, 제목을 외부에서 명시적으로 지정합니다.

```rust
use pgml::parse_pgml_with_title;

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
| `UIRenderer` | `Vec<ProcessedLine>` | `pgml_editor::ui_renderer` |
| `HtmlRenderer` | `String` | `pgml_editor::html_renderer` |
| `MarkdownRenderer` | `String` | `pgml_editor::markdown_renderer` (unit struct — `MarkdownRenderer`) |
| `PdfRenderer` | `Vec<u8>` | `pgml_editor::pdf_renderer` |

#### 사용 예

```rust
use pgml::{parse_pgml, Renderer};
use pgml_editor::html_renderer::HtmlRenderer;

let doc = parse_pgml("[H1] Hello")?;
let renderer = HtmlRenderer;
let html: String = renderer.render(&doc)?;
```

### PDF 진단 API (`pgml_editor::pdf_renderer`)

`PdfRenderer` 는 트레이트를 그대로 두고, 진단 정보를 담는 **inherent 메서드**를 추가로 제공합니다.
(트레이트 시그니처 불변 — SDD §3.2)

```rust
pub struct PdfRenderer;

impl PdfRenderer {
    /// 바이트 + 폰트 진단. `Renderer::render` 는 본 메서드의 `bytes` 에 위임한다.
    pub fn render_with_outcome(&self, doc: &Document) -> Result<PdfRenderOutcome, RenderError>;
}

pub struct PdfRenderOutcome {
    pub bytes: Vec<u8>,
    pub font: FontStatus,
}

pub enum FontStatus {
    /// 시스템 폰트 로드 성공 — 값은 실제 사용된 경로. 내장 데이터는 접촉하지 않는다.
    External(String),
    /// 시스템 폰트 부재 → 앱 내장 나눔고딕(xz)을 **메모리에서만** 해제해 사용. 디스크 파일 0건.
    Embedded,
    /// 내장 해제마저 실패한 예외 → 빌트인 Helvetica. 한글이 두부로 보일 수 있어 UI 경고 대상.
    FallbackBuiltin,
}

/// 산출물 PDF `Info` dict 의 `Subject`/저작권 고지 문구(=`THIRD_PARTY_NOTICES` 와 동일).
pub const FONT_COPYRIGHT_NOTICE: &str;
```

**폰트 해석 순서 (불변식):**

| 순서 | 조건 | 결과 | 디스크 I/O |
|:--:|---|---|---|
| ① | `Preferences::font_paths` 중 하나라도 파싱 성공 | `External(path)` | 없음(내장 데이터 미접촉) |
| ② | ① 전부 실패 → 내장 `NanumGothic.ttf.xz` 메모리 해제 성공 | `Embedded` | **없음**(임시파일 포함 0건) |
| ③ | ② 해제/파싱 실패(예외) | `FallbackBuiltin` | 없음 |

- **Lazy:** ② 는 ① 이 전부 실패했을 때만 수행되고, 해제 결과는 프로세스 수명 동안 메모리에만
  캐시됩니다(디스크 캐시 금지).
- **Bold face:** 내장 경로에서는 Regular + Bold 를 함께 등록해 `[B]` 서식을 유지합니다.
  시스템 경로에서 Bold face 가 없으면 Regular 로 무음 폴백합니다(무크래시·무왜곡).
- **메타데이터:** 생성된 PDF 의 `Info` dict 에 `Producer`/`Creator`/`Subject`/`Keywords` 로
  폰트 저작권(OFL 1.1) 고지를 기록합니다.

## Key Types

### `Document` (`pgml::ast::Document`)

```rust
pub struct Document {
    pub metadata: DocumentMetadata,
    pub blocks: Vec<Block>,
}
```

### `Block` / `BlockType` (`pgml::ast`)

블록 타입: `Heading`, `Paragraph`, `CodeBlock`, `BlockQuote`, `List`, `Table`, `HorizontalRule`, `Footnote`

### `InlineSpan` (`pgml::ast`)

인라인 텍스트 조각과 속성(`SpanAttr`) 벡터.

### `FormatFlags` (`pgml::span`)

서식 5종을 담는 **단일 비트필드**(ADR-003 확정, `F1=A F2=B`). `bitflags` crate 를 쓰지 않는 수제 newtype 이며 `u8` 하나로 직렬화된다.

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FormatFlags(u8);

impl FormatFlags {
    pub const EMPTY: Self;
    pub const BOLD: Self;           // 0b0000_0001 (1)
    pub const ITALIC: Self;         // 0b0000_0010 (2)
    pub const UNDERLINE: Self;      // 0b0000_0100 (4)
    pub const STRIKETHROUGH: Self;  // 0b0000_1000 (8)
    pub const HIGHLIGHT: Self;      // 0b0001_0000 (16)
    pub const OBLIQUE: Self;        // 0b0010_0000 (32) — 예약, 미사용

    pub const fn from_bits_truncate(bits: u8) -> Self;
    pub const fn bits(self) -> u8;
    pub const fn contains(self, other: Self) -> bool;
    pub const fn is_empty(self) -> bool;
    pub fn insert(&mut self, other: Self);
    pub fn remove(&mut self, other: Self);
}
```

**계약 규칙**

1. 비트 값은 **영구 고정**이다(ADR-003 `F1`). 변경은 ADR 개정 없이 불가하다.
2. `!`(Not) 연산자는 **제공하지 않는다** — 미지정 비트까지 켜지므로 해제는 `remove()` 만 사용한다.
3. `from_bits_truncate` 는 알려진 비트(0~5)만 보존한다. 모르는 상위 비트는 버린다(단일 저장소 전제, 문서화된 손실).
4. `Default` = `EMPTY`(0). 색(`has_color`/`color`)과 각주(`footnote`)는 **비트가 아니며** 별도 필드로 유지된다.
5. `pgml` 루트로 재공개(`pub use`)하지 않는다 — 소비처는 `pgml::span::FormatFlags` 경로를 쓴다.

### `SpanData` (`pgml::span`)

렌더러가 UI로 넘기는 표시 단위(ADR-S5 D1=A). `text` 는 **원문 그대로**이며 렌더러 치환은 금지된다(ADR-004 G7).

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SpanDataWire")]   // 구버전 bool 5필드 수용 (ADR-003 F3=A)
pub struct SpanData {
    pub text: String,
    pub flags: FormatFlags,          // 서식 5종(B/I/U/CL/HL) 단일 비트필드
    pub has_color: bool,
    pub color: String,
    #[serde(default)] pub footnote: Option<u32>, // 각주 참조 번호(1-based), 없으면 None
}
```

**제거된 필드 (ADR-003 `F6=A`)**: `bold` · `italic` · `underline` · `strikethrough` · `highlight`.
접근자 병행 없이 **전면 제거**했으며 두 표현의 공존은 금지된다(SSOT). 누락된 소비처는 컴파일 에러로 검출된다.

**직렬화 형식 (ADR-003 `F3`)**

| 방향 | 형식 |
|---|---|
| 쓰기(정본) | `{"text":"…","flags":3,"has_color":false,"color":"","footnote":null}` — 구 bool 키를 다시 쓰지 않는다 |
| 읽기 | ① `flags` 가 있으면 그 값이 정본 ② 없으면 구 키 `bold/italic/underline/strikethrough/highlight` 를 OR 조립 ③ 둘 다 없으면 `EMPTY` |

Slint 측 `SpanData` 는 optional int 가 없어 `footnote: int` 의 **0 = 참조 없음** 센티널을 쓰고,
서식은 `flags: int` 로 전달된다(ADR-003 `F4=A`). **Slint 에는 비트 AND 연산자(`&`)가 없으므로**
표면 판정은 `types.slint` 의 전역 함수 `FormatFlags.has(flags, bit)` 를 경유한다
(구현: `flags mod (2·bit) >= bit`, 2ⁿ 비트 전용). 숫자 리터럴 마스킹은 금지된다.

### `WrappedRow` (`pgml_editor::wrap`)

시각 행(래핑 단위) — ADR-S5 D2=A. Slint `WrappedRow` 와 1:1 대응한다.

```rust
pub struct WrappedRow { pub spans: Vec<pgml::span::SpanData> }

pub fn wrap_spans(spans: &[SpanData], budget: usize) -> Vec<WrappedRow>;
```

- 문자 셀 폭: 한글/CJK = 2, 탭 = 4, 그 외 = 1. 행 예산은 `WRAP_CHARS_PER_ROW`(현재 80, `pub(crate)`)에서 시작한다.
- 불변식: ① 모든 문자가 정확히 한 행에 한 번 ② span·문자 경계 분할 ③ 조각은 스타일 복제 ④ 예산 초과 단일 문자는 단독 행 ⑤ 빈 라인은 1행 ⑥ `ProcessedLine` 1개 = raw 1줄 유지(래핑은 파생 데이터) ⑦ 원본 `spans`/`clean_text` 불변.
- 표 셀에는 래핑을 적용하지 않는다(결정 기록 리스크 R4).

## 직렬화 (`pgml::serialize`) — ADR-S7 §2.1

AST/뷰모델을 **정본 표기** PGML 로 다시 쓰는 계층. 문서 단위와 표 단위 두 경로가 있다.

```rust
// 문서 단위 — 정본 표기 생성
pub fn serialize_document(doc: &Document) -> Result<String, SerializeError>;
pub fn serialize_document_lines(doc: &Document) -> Result<Vec<String>, SerializeError>;
pub fn structural_eq(a: &Document, b: &Document) -> bool;

// 표 단위 — 표기 보존(표 편집기 소비자)
pub enum TableTag { Tbl, Tl, Tb }
pub struct TableNotation { pub tag: TableTag, pub title_delim: Option<char> }
pub fn escape_cell(cell: &str) -> String;
pub fn serialize_table(n: &TableNotation, title: &str, rows: &[Vec<String>]) -> Result<Vec<String>, SerializeError>;
pub fn serialize_table_from_rendered(n: &TableNotation, title: &str, rendered_rows: &[Vec<String>]) -> Result<Vec<String>, SerializeError>;
```

**불변식**

1. **구조 왕복** — `structural_eq(parse(serialize(doc)), doc)`. 비교에서 `NodeId`·`SourceSpan`·`DocumentMetadata` 는 제외하고, 인라인은 **인접 동일 속성 런을 병합 + 각 런 텍스트 `trim`** 후 비교한다. 텍스트 없는 문단(각주 참조 전달용)은 양측에서 제외한다.
2. **멱등** — `serialize(parse(serialize(doc)))` 는 `serialize(doc)` 와 **바이트 동일**.
3. **오류는 타입** — `SerializeError::CellContainsDelimiter { row, col, kind }`. 사용자향 한국어 문구 생성은 **표면(에디터) 책임**이다.

**표기 손실 목록(계약 — 호출자는 이 목록을 알고 써야 한다)**

| # | 손실 항목 | 대체 |
|:--:|---|---|
| 1 | 표 여는 태그 별칭(`TL`/`TB`)·제목 구분자·셀 구분자 원표기(공백4) | 정본 `[TBL]`·탭 (표기 보존이 필요하면 `serialize_table` 경로 사용) |
| 2 | `[HZ]`·`[HRZ]` / `*` 목록 표식 / `# ` 관용 표기 | `[HR]` / `- ` / `#. ` |
| 3 | 들여쓰기 공백4 표기, 원본 빈 줄 개수, 주석 라인 | 탭, 블록당 빈 줄 1개, 소실 |
| 4 | **각주 참조 마커**(`SpanAttr::FootnoteRef`)와 참조 전용 빈 문단 | 미방출(각주 **본문 블록**은 `[FN]`~`[/FN]` 로 보존) |
| 5 | **인용 내부의 문단 외 블록**(목록 등) | 인라인 텍스트로 평탄화 — 파서가 인용 내용을 인라인으로만 취급한다 |

> 4·5 는 파서/계약의 구조적 한계다. 표기 보존·구조 정규화가 목적인 경로(포맷 명령)는 직렬화기를 쓰지 않는다 — `pgml::format`(라인 기반)을 쓴다.

## 포맷 정규화 (`pgml::format`) — ADR-S7 §2.4

원문 **라인**을 표기 보존한 채 정규화한다. AST 를 거치지 않으므로 별칭·구분자 원표기·목록 표식이 손실되지 않는다.

```rust
pub fn normalize_newlines(input: &str) -> String;            // CRLF/CR → LF
pub fn normalize_lines(raw: &[String]) -> Vec<String>;       // 순수, 라인 단위
pub fn trailing_ws_insensitive_eq(a: &Document, b: &Document) -> bool; // 포맷 전용 구조 비교
```

**허용 규칙(전부)** — ① 개행 정규화 ② 각 라인 후행 공백·탭 제거 ③ 연속 빈 줄 최대 1줄 ④ 파일 선두 빈 줄 제거.

**예외 구간(정규화 제외, 여는/닫는 태그 라인 포함)**

| 구간 | 이유 |
|---|---|
| `[CD]` ~ `[/CD]` | 코드의 후행 공백은 의미를 가진다 (G9) |
| `[TL]`/`[TB]`/`[TBL]` ~ 대응 닫는 태그 | 셀 개수 = 구분자 개수이므로 후행 탭 트리밍은 **마지막 빈 셀 소실** (G3) |

**금지 규칙** — 셀 구분자 변환(공백4→탭), 목록 표식 변환(`*`→`-`, `# `→`#. `), 들여쓰기 문자 변환, 태그 표기 변경(`[HZ]`→`[HR]`, `[TL]`→`[TBL]`), 파일 후행 개행 추가·제거.

**불변식**

1. **멱등** — `format(format(x)) == format(x)`.
2. **구조 항등** — `trailing_ws_insensitive_eq(parse(format(x)), parse(x))`.
   `structural_eq` 를 그대로 쓰지 않는 이유: 규칙 ②가 인라인 텍스트의 후행 공백을 바꾸므로 두 계약이 문자 그대로는 양립하지 않는다(실측). 이 프로젝션은 **포맷 전용**이며 직렬화 계약 §2.1 의 `structural_eq` 본체는 불변이다.
3. **검증 범위** — 불변식 1·2 는 `pgml_editor/tests/fixtures/*.pgml` 전건에 대해 실행한다(`format_invariant_test`).

## 경로 계층 (`pgml_editor::paths`) — ADR-S7 §2.3

사용자 설정·캐시·리포 로컬 산출물의 경계를 **한 곳에서만** 해석한다. 경로 문자열을 다른 모듈에서 조립하지 않는다.

| 용도 | 경로 | 오버라이드 |
|---|---|---|
| 사용자 설정 | `${XDG_CONFIG_HOME:-$HOME/.config}/pgml-editor/preferences.json` | `PGML_CONFIG_DIR` |
| 캐시·자동 저장 | `${XDG_CACHE_HOME:-$HOME/.cache}/pgml-editor/autosave/session.pgml` | `PGML_CACHE_DIR` |
| 리포 로컬 개발·테스트 | `.local_data/` (CWD 상대) | `PGML_DATA_DIR` |

```rust
pub struct PgmlPaths { pub config_dir: PathBuf, pub cache_dir: PathBuf, pub data_dir: PathBuf }
impl PgmlPaths {
    pub fn resolve<F: Fn(&str) -> Option<String>>(lookup: F) -> Self; // 순수 — 환경 주입
    pub fn from_env() -> Self;
    pub fn prefs_path(&self) -> PathBuf;
    pub fn autosave_dir(&self) -> PathBuf;
    pub fn session_snapshot_path(&self) -> PathBuf;
    pub fn session_meta_path(&self) -> PathBuf;
    pub fn legacy_prefs_path(&self) -> PathBuf;   // 마이그레이션 원본 — 삭제 금지
    pub fn migration_marker_path(&self) -> PathBuf;
}
```

## 설정 (`pgml_editor::config`) — ADR-S7 §2.3

```rust
pub enum TableEditMode { Wysiwyg, Hybrid, Text }
impl TableEditMode {
    pub fn to_index(&self) -> i32;          // Slint `table-edit-mode` 속성값
    pub fn from_index(index: i32) -> Self;  // 범위 밖은 Wysiwyg 폴백
}
pub struct Preferences { pub font_paths: Vec<String>, pub table_edit_mode: TableEditMode }

pub fn load_preferences() -> Preferences;
pub fn load_preferences_with_report(paths: &PgmlPaths) -> PrefsLoad; // + MigrationOutcome
pub fn save_preferences(prefs: &Preferences);
pub fn save_preferences_to(paths: &PgmlPaths, prefs: &Preferences);
```

**마이그레이션 순서:** 표식 확인 → 원본 존재 → 원본 유효성 검증 → 복사 → 사본 검증 → 표식 생성. 어느 단계든 실패하면 신 경로를 덮어쓰지 않고 구 경로를 계속 사용한다(구 파일 **미삭제** = 롤백 자산).

> **설정 재로드 지점(S7-5a):** 사이드바 "Settings" 진입 시 `MainWindow.settings-opened` 콜백이 발생하고, Rust 가 디스크 값을 다시 읽어 `table-edit-mode` 를 갱신한다. 매핑은 `TableEditMode::to_index/from_index` **단일 구현**을 시작 시퀀스와 공유한다.

## 자동 저장·복구 (`pgml_editor::autosave` · `pgml_editor::startup`) — ADR-S7 §2.5

```rust
// 판정 (순수)
pub struct AutosavePolicy { pub idle_ms: u64, pub min_interval_ms: u64 } // 2_000 / 5_000
pub fn should_snapshot(&self, now_ms, last_edit_at_ms, last_snapshot_at_ms, dirty) -> bool;

// 스케줄 상태 (S7-4c — 시간만 보관, 타이머는 핸들러 소유)
pub struct AutosaveSchedule { /* policy, last_edit_at_ms, last_snapshot_at_ms */ }
impl AutosaveSchedule {
    pub fn next_delay_ms(&self, now_ms: u64, dirty: bool) -> Option<u64>; // Some(0)=기록, Some(ms)=재예약, None=타이머 해제
    pub fn note_edit(&mut self, now_ms: u64);
    pub fn note_snapshot(&mut self, now_ms: u64); // 쓰기 성공 시에만
    pub fn reset(&mut self);                      // 문서 교체 시
}

// I/O
pub struct AutosaveStore { /* snapshot_path, meta_path */ }
impl AutosaveStore {
    pub fn from_paths(paths: &PgmlPaths) -> Self;
    pub fn write(&self, source: &str, original_path: Option<&Path>, snapshot_at_ms: u64) -> io::Result<()>;
    pub fn read(&self) -> Option<Snapshot>;
    pub fn delete(&self) -> io::Result<()>; // 멱등
    pub fn exists(&self) -> bool;           // 본문 기준
}
pub enum SnapshotDeleteTrigger { SaveSucceeded, NewDocument, DiscardRecovery }
pub fn delete_snapshot_on(store: &AutosaveStore, trigger: SnapshotDeleteTrigger) -> io::Result<()>;
```

**시작 시퀀스(①~⑥):** `resolve_paths` → `load_configuration` → `inspect_recovery` → `resolve_recovery` → `decide_document` → 핸들러 등록. 복구가 시작 문서보다 **우선**하며, 복구 시 `is_dirty = true`·`document_path` 만 복원하고 **파일 쓰기는 없다**. 프롬프트는 `RecoveryPrompt` 트레이트로 주입되어 rfd 대화상자 없이 3분기(복구/폐기/보류)가 검증된다. **S8 로케일 로드 삽입 지점 = `load_configuration` 직후 1곳.**

**스케줄 계약(S7-4c):** 편집 디바운스(150ms) 통과 후 2초 idle에서 1회, 최소 5초 스로틀. 스로틀 미달이면 `next_delay_ms` 가 **남은 간격**을 돌려주어 재예약을 강제한다(`None` 이면 타이머가 꺼져 그 편집이 영영 기록되지 않는다). 강제 종료 회귀는 [`autosave_forced_kill_test.rs`](../pgml_editor/tests/autosave_forced_kill_test.rs) 가 고정한다.

## 국제화 (`pgml_editor::i18n`) — ADR-S8 §2.2 (`D-S8-2=A` · `D-S8-3=A` · `D-S8-4=A`)

```rust
pub enum Locale { Ko, En }                       // 기본 ko (`#[serde(default)]`)
impl Locale {
    pub fn code(self) -> &'static str;           // "ko" / "en"
    pub fn from_code(code: &str) -> Option<Self>; // 알 수 없는 값은 None → 호출부가 ko 폴백
    pub fn all() -> [Locale; 2];                 // 검사가 순회하는 정본 목록
}

pub type Catalog = BTreeMap<String, String>;
pub enum LoadOutcome { Loaded, Fallback(String) }

pub fn parse_catalog(json: &str) -> Option<Catalog>;
pub fn embedded(locale: Locale) -> Catalog;      // include_str! 로 내장
pub fn lookup(catalog: &Catalog, key: &str) -> String;                            // ① 값 → ② ko → ③ 키 원문
pub fn lookup_fmt(catalog: &Catalog, key: &str, args: &[(&str, String)]) -> String; // + `{이름}` 치환
pub fn tr(locale: &Locale, key: &str) -> String;
pub fn tr_fmt(locale: &Locale, key: &str, args: &[(&str, String)]) -> String;
pub fn load_strings(locale: &Locale) -> (Strings, LoadOutcome);                    // `PGML_LOCALE_DIR` 오버라이드
pub fn load_strings_in(dir: Option<&Path>, locale: Locale) -> (Strings, LoadOutcome);

// 키 정본 — `i18n::catalog`
pub const KEYS: [&str; 89];            // `assets/locales/{ko,en}.json` 과 1:1 (테스트로 강제)
pub const SLINT_KEYS: [&str; 58];      // Slint `Strings` 필드와 1:1
pub const RUST_ONLY_KEYS: [&str; 31];  // Rust 토스트·대화상자 전용
pub fn build(cat: &Catalog) -> Strings;
```

**두 계층 규칙(S8-4):** 표면에 보이는 라벨은 `Strings` **하나**로 Slint 에 주입하고(`SLINT_KEYS`), Rust 가 동적으로 만드는 토스트·대화상자 문구는 `tr`/`tr_fmt` 로 조회한다(`RUST_ONLY_KEYS`). `SLINT_KEYS + RUST_ONLY_KEYS = KEYS` 는 테스트로 고정된다 — Rust 전용 키에 Slint 필드를 만들면 아무도 읽지 않는 죽은 필드가 되기 때문이다.

**자리표시자 규칙:** 문구 **전체**가 카탈로그 소유다. 어순이 로케일마다 다르므로 호출부는 인자만 넘긴다 — `tr_fmt(&locale, "toast.saved", &[("name", display)])` → `저장됨: a.pgml` / `Saved: a.pgml`. 인자를 빠뜨리면 `{name}` 이 그대로 남는다(문구 소실보다 안전).

**폴백 체인:** ① 로케일 값 → ② 내장 ko 값 → ③ 키 원문. **절대 빈 문자열을 반환하지 않는다.** 파일 부재·파싱 실패는 내장 ko 로 폴백하고 사유를 토스트 1건(최우선 순위)으로 알린다.

**적용 시점:** `prepare_startup` **②-b**(`load_configuration` 직후 1곳)에서 최초 주입. `settings-opened` 콜백은 `Preferences.language` 를 다시 읽어 `strings` 를 재주입하고 `EditorHandlers::set_locale` 로 Rust 토스트 문구의 로케일 정본을 갱신한다.

**하드코딩 금지 강제:** [`i18n_sweep_test.rs`](../pgml_editor/tests/i18n_sweep_test.rs) 가 `editor.slint` · `types.slint` · `components/table.slint` 를 직접 스캔해, `strings.*` 바인딩이 아닌 사용자향 `text:` · `tooltip-text:` · `root.dialog-*` 대입 · `title:` 리터럴을 **0** 으로 강제한다. 허용 목록은 제품·포맷 고유명(`PGML Editor` · `WYSIWYG`)과 ASCII 알파벳이 없는 아이콘 글리프뿐이다.

## 정책 (Policy)

### `escape_html()` (`pgml::span`)

```rust
pub fn escape_html(s: &str, _in_code: bool) -> String;
```

HTML 렌더러가 텍스트를 출력하기 전에 호출하는 **유일한 인코딩 함수**다(ADR-S6 F1).

1. **문자 단위 단일 패스** 인코딩이며 대상은 `&`, `<`, `>`, `"`, `'` 다.
2. **코드 블록 텍스트와 일반 텍스트에 동일 규칙**을 적용한다 — 예외 없다(두 번째 인자 `_in_code` 는 현재 사용하지 않는다).
3. 이미 존재하는 엔티티(`&` 등)를 보존하는 **"이중 인코딩 회피" 방식은 채택하지 않는다.** 원문 손실 위험이 있기 때문이다.
4. 따라서 `escape_html()` 은 **멱등이 아니다.** 호출 지점은 텍스트당 **1회**여야 하며, 이 보장은 [`html_renderer.rs`](../pgml_editor/src/html_renderer.rs) 가 담당한다.

> **회귀 방지:** 호출을 중복 추가하면 `&` → `&amp;` 처럼 원문이 변형된다. 새 렌더 경로를 추가할 때는 인코딩을 직접 하지 말고 이 함수를 **한 번만** 통과시킨다.

## Editor 전용 내부 API (`pgml_editor`, `pub(crate)`)

| 함수 | 역할 |
|------|------|
| `handlers::file::export_document(source, ExportFormat)` | 파싱 → HTML/Markdown 렌더. 실패 시 `Err(한글 메시지)` — 파일을 만들지 않는다 |
| `handlers::file::ExportFormat` | `Html` / `Markdown` (라벨·확장자·기본 파일명 제공) |
| `EditorHandlers::handle_export_html/markdown()` | rfd 저장 대화상자 → `export_document` → 파일 쓰기 → 토스트 |

> **`ProcessedLine.indent_level` (ADR-S6 §2.2-4):** 0 = 최상위, 표시 전용 파생값이다. `clean_text`·`spans[].text` 에는 들여쓰기를 주입하지 않으며(ADR-004 G7), Slint 는 `LineData.indent-level × Theme.indent-step`(16px) 만큼 좌측을 민다. 인용문 본문은 설계상 `depth 1` 이다(인용 자체가 한 단계 컨테이너).

> **Markdown 출력 규칙 (ADR-S5 F3):** 각주 정의는 문서 순번 `[^n]: …` 로 본문 `[^n]` 참조와 1:1 대응한다. `*` `_` `` ` `` `[` `]` `<` `>` 는 항상, `#` 는 행두에서만, `|` 는 표 셀에서만 이스케이프한다. `Highlight` → `<mark>`, `Color` → `<span style="color: …">` 인라인 HTML 로 출력하며 "unsupported" 주석은 더 이상 생성하지 않는다.

### `ParseError` (`pgml::error`)

파싱 단계 에러 (5 variants): `UnclosedTag`, `MismatchedCloseTag`, `InvalidHeaderLevel`, `InvalidColorValue`, `UnexpectedToken`.
모든 variant는 한국어 메시지를 제공하며 파서/렉서에서 실제로 생성됩니다(유령 정의 없음).

### `RenderError` (`pgml::error`)

렌더링 단계 에러 (5 variants).

## Cargo Feature Flags

현재 `pgml`/`pgml_editor` 크레이트는 **cargo feature flag를 정의하지 않습니다.** 모든 렌더러(UI/HTML/Markdown/PDF)는 기본으로 활성화됩니다.

> (정정) `pdf`/`html` feature flag는 초기 계획에 있었으나 실제로 구현되지 않았습니다. 도입 여부는 로드맵 Sprint 6 이후 재검토합니다.
