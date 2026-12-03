# SDD — Sprint 3: PDF 파이프라인 정비

> **문서 유형:** Sprint SDD (Software Design Document) + 인터페이스 스펙(SSOT)
>
> **스프린트 목표:** 레거시 PDF 경로를 AST [`PdfRenderer`](pgml_editor/src/pdf_renderer.rs:16) 단일 경로로 일원화하고, 인쇄 품질(자동 줄바꿈 / 표 그리드 / 한글 폰트)을 확보한다.
>
> **출처:** [`plans/sprint_roadmap.md`](plans/sprint_roadmap.md:81) · 백로그 [`kanban_hotfix.md`](kanban_hotfix.md:11) (`pgml-hotfix-pdf-001`, `pgml-hotfix-pdf-002`, `pgml-hotfix-ux-001`), [`kanban.md`](kanban.md:172) (`pgml-maintenance-cleanup-001`)
>
> **SBD/SSOT 원칙:** 본 문서 §3의 인터페이스 계약이 이번 스프린트의 단일 진실 원천(SSOT)이다. Code 모드는 본 계약을 그대로 따른다.
>
> **공통 검증 명령:** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets` (경고 0, 테스트 전체 통과)
>
> **WIP = 1:** S3-1 → S3-2 → S3-3 → S3-4 → S3-5 순으로 순차 진행하며, 완료분은 칸반에서 즉시 제거(Vaporization)한다.

---

## 1. 개요 및 범위

### 1.1 배경 (코드 근거)

| 사실 | 근거 |
|------|------|
| 현재 PDF 내보내기는 레거시 문자열 경로를 사용 중 | [`handle_export_pdf()`](pgml_editor/src/handlers/file.rs:115)가 `raw_lines`를 그대로 [`crate::pdf_exporter::export_to_pdf()`](pgml_editor/src/pdf_exporter.rs:3)에 전달 |
| AST 기반 렌더러는 이미 존재하나 미배선 | [`PdfRenderer`](pgml_editor/src/pdf_renderer.rs:16) + `impl Renderer` (Output = `Vec<u8>`) 구현 완료 |
| 레거시 익스포터는 텍스트만 그리며 표 구조를 무시 | [`export_to_pdf()`](pgml_editor/src/pdf_exporter.rs:39)가 `lines`를 평면 출력, `\t` 기반 셀 정보 소실 |
| 래핑 부재로 A4 폭 초과 텍스트가 절단 | [`block_to_pdf_lines()`](pgml_editor/src/pdf_renderer.rs:107)는 `Vec<String>`을 무측정 1:1 출력 |
| 표는 탭 조인으로 열 정렬 붕괴 | [`BlockType::Table`](pgml_editor/src/pdf_renderer.rs:161) 분기에서 `cells.join("\t")` |
| 폰트 폴백이 무음(사용자 미인지) | [`load_font()`](pgml_editor/src/pdf_renderer.rs:82)이 실패 시 Helvetica로 조용히 폴백 |
| `Untitled.pgml` 저장 시 다이얼로그 미경유 | [`handle_save()`](pgml_editor/src/handlers/file.rs:71)가 `file_name`을 그대로 `std::fs::write` 경로로 사용 |
| 인라인 서식이 PDF에 전혀 반영되지 않음 | [`block_to_pdf_lines()`](pgml_editor/src/pdf_renderer.rs:117)가 `s.text`만 결합하여 `attrs`(Bold/Italic/Color) 소실 |

### 1.2 범위 (In / Out)

- **In-Scope:** `pdf-001`(S3-1), `pdf-002`(S3-2), `ux-001`(S3-3), 인라인 서식 범위 확정 + Bold/Italic face 선택(S3-4, 스펙 결정 + 최소 구현), **앱 내장 압축 CJK 폰트 폴백 + 라이선스 고지(S3-5)**.
- **Out-of-Scope (Sprint 4+):** `perf-001` 타이핑 렉(디바운싱), `ux-002` CJK 이탤릭(to_unicode_italic 제거 / Phase 6 FormatFlags), **E4(서브셋·fonttools — 도구 미설치로 미채택, §6.2 R9)**, 그 외 kanban 백로그.
- **원칙:** 본 SDD는 **설계/스펙 문서**이며, 문서 자체가 소스를 수정하지 않는다. 소스 변경은 후속 Code 모드가 수행한다.

### 1.3 완료 기준 (로드맵 제공, 4개)

1. PDF 내보내기가 `PdfRenderer` **단일 경로**로 동작
2. A4 가용폭 초과 텍스트가 **잘리지 않음**
3. 표 **열 정렬 유지** + **한글 폰트 정상 출력**
4. `Untitled.pgml` 저장 시 **파일 다이얼로그** 표시

---

## 2. 작업 분해 및 구현 순서

### 2.1 권장 순서와 의존성 근거

```mermaid
flowchart TD
    S31[S3-1 pdf-001 단일 경로 교체] --> S32[S3-2 pdf-002 레이아웃 래핑 표 그리드 폰트 토스트]
    S32 --> S34[S3-4 인라인 서식 범위 확정 및 최소 반영]
    S32 --> S35[S3-5 내장 압축 CJK 폰트 폴백 + 라이선스 고지]
    S34 --> S35
    S33[S3-3 ux-001 Untitled 저장 유도]
    S31 --> CLEAN[pgml-maintenance-cleanup-001]
    S35 --> SPRINT5[Sprint 5 표현 완성]
    note1[칸반 순차 삽입 S3-1 S3-2 S3-3 S3-4 S3-5]
```

- **S3-1 → S3-2 (강한 의존):** `handle_export_pdf()`가 `PdfRenderer`를 호출하게 되면, S3-2가 개편하는 [`block_to_pdf_lines()`](pgml_editor/src/pdf_renderer.rs:107)가 실제 사용자 경로에 진입한다. 즉 S3-2의 래핑/표/폰트 개선은 S3-1 배선 후에야 검증 가능하다. 역순으로 하면 개선 효과가 검증되지 않는다.
- **S3-2 → S3-4 (강한 의존):** S3-2에서 도입하는 텍스트 파이프라인(측정/래핑용 중간 표현 §3.2)이 인라인 서식을 **운반(carry)** 할 수 있어야 S3-4가 그 위에 서식 렌더링을 얹는다. S3-4의 타입(`PdfStyle`/`PdfRun`)은 S3-2에서 먼저 정의되므로, S3-4는 S3-2 이후에 확정한다.
- **S3-2 → S3-5 (강한 의존):** S3-5의 폰트 해석 순서(§3.2)는 S3-2가 정의하는 폰트 로드 계약(`FontStatus`, `load_font`)을 확장한다. 시스템 폰트 부재 시의 내장 폴백은 S3-2의 `FontStatus::FallbackBuiltin` 진단 채널 위에 `Embedded` 분기를 얹는 형태이므로 S3-2 이후에 안전하게 확정된다. (S3-4와는 독립 — 서로 다른 순서로도 가능하나 칸반 순번 편의상 S3-4 뒤에 배치.)
- **S3-3 (독립):** [`handle_save()`](pgml_editor/src/handlers/file.rs:71) 분기 추가만으로 완결되며 PDF 파이프라인과 무관하다. 병렬/임의 순서 가능하나, 로드맵/백로그 순번 편의상 S3-2 뒤에 배치한다.
- **cleanup-001 (선행 = S3-1):** §2.3 참조.

### 2.2 작업 정의 한눈에 보기

| 순서 | ID (백로그) | 제목 | 대상 파일 | 성격 |
|:---:|:---|:---|:---|:---|
| 1 | `pgml-hotfix-pdf-001` | PDF 단일 경로 교체 + 레거시 제거 | [`handlers/file.rs`](pgml_editor/src/handlers/file.rs), [`lib.rs`](pgml_editor/src/lib.rs:28), `pdf_exporter.rs` 삭제 | 리팩터링 |
| 2 | `pgml-hotfix-pdf-002` | 레이아웃(래핑/표 그리드/폰트 토스트) | [`pdf_renderer.rs`](pgml_editor/src/pdf_renderer.rs) | 기능 |
| 3 | `pgml-hotfix-ux-001` | `Untitled.pgml` 저장 → Save As 리디렉션 | [`handlers/file.rs`](pgml_editor/src/handlers/file.rs:71) | UX |
| 4 | (신규 `pdf-003`) | 인라인 서식 범위 확정 + 최소 반영 | [`pdf_renderer.rs`](pgml_editor/src/pdf_renderer.rs), `docs/*` | 스펙+기능 |
| 5 | (신규 `pdf-004`) | 앱 내장 압축 CJK 폰트 폴백 + 라이선스 고지 | [`pdf_renderer.rs`](pgml_editor/src/pdf_renderer.rs), [`config.rs`](pgml_editor/src/config.rs), `assets/fonts/*`, `THIRD_PARTY_NOTICES`, [`ui/editor.slint`](pgml_editor/ui/editor.slint) | 기능+법무 |

### 2.3 S3-1 ↔ `pgml-maintenance-cleanup-001` 중복/소유권/순서 결정

**현황(중복):**
- [`kanban.md`](kanban.md:172) `pgml-maintenance-cleanup-001` 할일 1번에 "`convert_pgml_to_rich_text_by_lines`, **`export_to_pdf`** 등 불필요 레거시 함수 제거"가 포함됨.
- Sprint 3 `pdf-001`도 "[`pdf_exporter.rs`](pgml_editor/src/pdf_exporter.rs:3) 의존 제거"를 명시 → **`export_to_pdf` 제거 소유권이 충돌**.

**결정 (권위 있는 단일 소유):**

| 자산 | 단독 소유(Owner) | 시점 | 근거 |
|------|:---:|:---:|------|
| `pdf_exporter.rs` 파일 삭제 | **S3-1** | Sprint 3 | PDF 단일 경로화의 필수 전제. 삭제 대상은 [`lib.rs`](pgml_editor/src/lib.rs:28)의 `pub mod pdf_exporter;`, 파일 자체, [`handlers/file.rs`](pgml_editor/src/handlers/file.rs:123) 유일 호출부 |
| `export_to_pdf` 함수 제거 | **S3-1** | Sprint 3 | 위와 동일 자산 — 중복 소유 금지 |
| `legacy_renderer.rs` / `convert_pgml_to_rich_text_by_lines` 제거 | **cleanup-001** | Sprint 3 **이후** | Sprint 3 범위 외. 단 [`legacy_renderer.rs`](pgml_editor/src/legacy_renderer.rs:3) 헤더가 "수정 금지"를 선언하고 있고 참조 여부 확인 필요(§6 리스크 R4) |
| 미사용 크레이트 정리, 워크스페이스 전역 Clippy | **cleanup-001** | Sprint 3 이후 | 전역 정비 성격 |

**순서 규칙:**
1. S3-1이 `pdf_exporter.rs` 및 호출부를 **먼저** 제거한다.
2. `cleanup-001` 착수 시, [`kanban.md`](kanban.md:177) 할일 1번에서 **`export_to_pdf` 항목을 제거**(S3-1에서 완료되었으므로)하고 `convert_pgml_to_rich_text_by_lines`만 남긴다. 이 문서 갱신은 본 SDD의 산출 범위에 포함(§7 칸반 반영 제안에 반영).
3. `cleanup-001`은 S3-1 **완료 이후**에만 착수(WIP=1 준수).

> **결과:** 이번 스프린트에서 `export_to_pdf`/`pdf_exporter.rs` 제거는 **오직 S3-1**만 수행한다. `cleanup-001`과의 중복은 본 결정으로 소거된다.

---

## 3. 인터페이스 계약 (SSOT)

> Code 모드는 본 절의 시그니처/타입/열거형을 **그대로** 구현한다. 임의 변경이 필요하면 본 SDD를 먼저 개정한다.

### 3.1 S3-1: 내보내기 진입점 계약

**변경 대상:** [`handle_export_pdf()`](pgml_editor/src/handlers/file.rs:115)

```rust
// handlers/file.rs — 시그니처 불변 (pub(crate) fn handle_export_pdf(&self))
// 내부 로직 계약:
pub(crate) fn handle_export_pdf(&self);
```

**동작 계약(의사코드, SSOT):**

```text
1. rfd FileDialog 로 .pdf 저장 경로 획득 (실패/취소 시 즉시 반환)
2. raw_lines.join("\n") → pgml::parse_pgml(&src)
   - Err(e) => 토스트 "PDF 내보내기 실패: 파싱 오류 — {e}" 후 반환 (파일 미생성)
3. let outcome = crate::pdf_renderer::PdfRenderer.render_with_outcome(&doc)?
   - Ok(o)  => o.bytes 를 std::fs::write(path, bytes)
   - Err(e) => 토스트 "PDF 내보내기 실패: {e}"
4. 폰트 진단에 따른 토스트 (§3.2 폰트 해석 순서):
   - Ok(o).font == FontStatus::FallbackBuiltin → 한글 폰트 경고 토스트 (별도 문구; 내장 폴백까지 실패한 예외 케이스)
   - Ok(o).font == FontStatus::External(path) | Embedded → 정상, 무음(부가 토스트 없음)
5. 성공 시 토스트 "PDF exported successfully"
```

**제거 계약(S3-1):**
- 삭제: 파일 [`pgml_editor/src/pdf_exporter.rs`](pgml_editor/src/pdf_exporter.rs)
- 삭제: [`lib.rs`](pgml_editor/src/lib.rs:28) 의 `pub mod pdf_exporter;`
- 수정: [`handlers/file.rs`](pgml_editor/src/handlers/file.rs:123) 의 `crate::pdf_exporter::export_to_pdf(...)` 호출 전면 제거
- 불변: [`pgml_editor/Cargo.toml`](pgml_editor/Cargo.toml:9) 의 `printpdf = "0.10.0"` 유지 ([`pdf_renderer.rs`](pgml_editor/src/pdf_renderer.rs:9)가 계속 사용)

### 3.2 S3-2: 레이아웃 계약 (`pdf_renderer.rs`)

**신규 타입/상수:**

```rust
// ── 페이지 기하 상수 (mm) ──────────────────────────────
pub const PAGE_WIDTH_MM: f32 = 210.0;   // A4
pub const PAGE_HEIGHT_MM: f32 = 297.0;  // A4
pub const MARGIN_LEFT_MM: f32 = 20.0;
pub const MARGIN_RIGHT_MM: f32 = 20.0;
pub const CONTENT_WIDTH_MM: f32 = PAGE_WIDTH_MM - MARGIN_LEFT_MM - MARGIN_RIGHT_MM; // 170.0

/// 폰트 로드 결과 — 무음 폴백을 제거하기 위한 진단 채널. (D3=A 확정, E1c 반영)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontStatus {
    /// 시스템 폰트 로드 성공. 값은 사용된 경로. (압축 해제/디스크 쓰기 전무)
    External(String),
    /// 시스템 폰트 부재 → 내장 xz 데이터를 **메모리에서만** 해제하여 사용. 디스크 파일 미생성.
    Embedded,
    /// 내장 해제마저 실패(예외) → 빌트인 Helvetica 폴백(한글 두부 우려). UI는 이 경우만 토스트.
    FallbackBuiltin,
}

/// PDF 렌더 산출물 — 바이트 + 진단.
#[derive(Debug, Clone)]
pub struct PdfRenderOutcome {
    pub bytes: Vec<u8>,
    pub font: FontStatus,
}

/// 폰트 해석 순서 계약 (SSOT, E1c) — Lazy & no-disk invariant.
///
/// 1. `config.font_paths`(시스템 폰트) 순회 → 성공 시 `FontStatus::External(path)`.
///    **이 경로에서는 압축 해제/디스크 쓰기가 전무하다**(내장 데이터 미접촉).
/// 2. 시스템 폰트가 전무할 때**만** 내장 xz 데이터를 **메모리에서만**(`Vec<u8>`) 해제하여
///    `ParsedFont::from_bytes` 에 **직접** 전달 → `FontStatus::Embedded`.
///    **디스크에 임시파일을 포함한 어떠한 파일도 생성하지 않는다(no-disk invariant).**
/// 3. 내장 해제가 실패(예외)할 때**만** `FontStatus::FallbackBuiltin` + 경고.
///
/// **Lazy:** 내장 해제는 PDF export 시점에, 시스템 폰트가 없을 때만 수행한다.
/// (선택) 프로세스 수명 동안 **메모리 캐시** 허용, **디스크 캐시 금지**.
///
/// > E1c 도입으로 기본 폴백이 `External` 부재 시 `Embedded` 로 승격되어, 두부(tofu)
/// > 시나리오는 사실상 소멸한다(`FallbackBuiltin` 은 내장 해제 예외 시에만 잔존).

/// 텍스트 폭 측정 근사기 (D2=A 확정: UPM per-mille 정수).
///
/// **근거(UPM):** OpenType `head.unitsPerEm`/`hmtx` 관례를 차용한 **1000 em 기준 고정소수점 근사**이며
/// 실측 metric 이 아니다. UPM과 px는 연산 부하가 동일(정수 add+cmp)이며, 선택 기준은 정밀도/표준이다.
/// CJK 전각=1000 per-mille, 그 외=500 per-mille 는 라틴 좁은 글리프(예: `i`, `l`)에 대해 실제보다
/// 크게 잡히는 **과대추정 편향(safety factor)** 을 가진다 → 완료 기준 ②(A4 초과 미절단)를
/// 구조적으로 보장한다(더 일찍 줄바꿈될 뿐 절대 초과하지 않음).
pub struct FontMetrics;

impl FontMetrics {
    /// 글자 advance(단위) — 1000 em 기준 per-mille 정수. 한글/CJK 전각=1000, 그 외=500, 제어문자=0.
    pub fn char_advance_units(ch: char) -> i32;

    /// 라인 누적 단위(i32)의 mm 환산 — **라인당 1회만** 수행.
    /// `width_mm = total_units as f32 / 1000.0 * font_size_pt * 0.352778`.
    pub fn units_to_mm(total_units: i32, font_size_pt: f32) -> f32;
}

/// A4 가용폭(mm) 초과 시 단어/음절 경계 자동 래핑. (D2=A 확정: UPM 정수 누적)
/// - 누적은 정수: `sum += char_advance_units(ch)`; 경계 비교는 `max_units` 로 **라인당 1회** 환산:
///   `max_units = (max_width_mm / 0.352778 / font_size_pt * 1000.0) as i32`.
/// - 1차: 공백(단어) 경계로 분할.
/// - 2차: 단일 토큰이 `max_units` 를 초과하면 문자(CJK 음절) 단위로 강제 분할.
/// - 빈 입력은 vec![String::new()] (빈 라인 1개) 반환. 그 외 빈 라인 미생성.
pub fn wrap_text_mm(text: &str, font_size_pt: f32, max_width_mm: f32) -> Vec<String>;

/// 표 그리드 레이아웃 (열 좌표 드로잉용).
#[derive(Debug, Clone)]
pub struct PdfTableLayout {
    /// 열별 폭(mm). 불변식: 합 == CONTENT_WIDTH_MM.
    pub col_widths_mm: Vec<f32>,
    /// 행별 셀 텍스트 (각 셀은 §3.4의 런-기반 라인 목록).
    pub rows: Vec<Vec<PdfCellLayout>>,
}

#[derive(Debug, Clone)]
pub struct PdfCellLayout {
    /// 셀 내부 가용폭(col_width − 셀 패딩)으로 래핑된 라인들.
    pub lines: Vec<PdfLine>, // PdfLine 은 §3.4
}
```

**함수 계약(변경):**

```rust
/// 블록 → PDF 요소 목록. 기존 반환 (Vec<String>, f32) 을 대체한다.
/// Why: 래핑/표 그리드/인라인 서식을 함께 표현하려면 문자열 단일 라인 표현으로는 부족하다.
pub(crate) enum PdfElement {
    Text(PdfLine),          // 서식 런을 포함하는 텍스트 라인 1개 (이미 래핑됨)
    HorizontalRule,          // 가로줄 (좌표 기반 드로잉)
    Table(PdfTableLayout),   // 표 그리드
}

pub(crate) struct BlockLayout {
    pub elements: Vec<PdfElement>,
    pub font_size_pt: f32, // 블록 기본 폰트 크기 (Heading 레벨 등)
}

fn block_to_pdf_lines(block: &Block) -> BlockLayout;
```

**표 폭 산정 알고리즘(계약):**
- 초기 열 폭 = `CONTENT_WIDTH_MM / n` (n = 최대 열 수, [`normalize_table_rows()`](../pgml/src/parser/block.rs:194) 패딩 결과 기준).
- 열 정렬 유지 요건: 모든 행이 **동일한 `col_widths_mm`** 로 그려지고, 셀 텍스트는 자기 열 폭으로 래핑된다.
- 행 높이 = 해당 행 셀 라인 수 최대값 × `line_height`.
- 그리드 선: printpdf 0.10 의 선/도형 Op 를 사용(정확한 variant 명은 printpdf 0.10 문서로 확정; Code 모드 확인 항목 §6 R5).

**렌더 진입점 계약(비파괴 확장):**

```rust
impl PdfRenderer {
    /// 진단 정보를 포함한 렌더. `Renderer::render` 은 본 메서드에 위임한다.
    pub fn render_with_outcome(&self, doc: &Document) -> Result<PdfRenderOutcome, RenderError>;
}

impl Renderer for PdfRenderer {
    type Output = Vec<u8>;
    // 계약: Ok(self.render_with_outcome(doc)?.bytes) 와 동치. 트레이트 시그니처 불변.
    fn render(&self, doc: &Document) -> Result<Self::Output, RenderError>;
}
```

> **트레이트 불변 원칙:** [`pgml::Renderer`](pgml/src/lib.rs:65) 의 `Output`/시그니처는 **변경하지 않는다**. 진단 채널은 inherent 메서드(`render_with_outcome`)로 추가하여 기존 4개 렌더러와의 대칭성을 유지한다.

### 3.3 S3-3: 저장 유도 계약

```rust
// handlers/file.rs — 시그니처 불변
pub(crate) fn handle_save(&self);
```

**동작 계약:**
- 진입 직후 `ui.get_file_name() == "Untitled.pgml"` 이면 즉시 `self.handle_save_as()` 로 위임하고 반환.
- 그 외에는 기존 로직(현재 경로에 저장) 유지.
- 상수: `UNTITLED_FILE_NAME: &str = "Untitled.pgml"` 을 [`handlers/file.rs`](pgml_editor/src/handlers/file.rs:19) 에 두고 [`confirm_save_if_dirty()`](pgml_editor/src/handlers/mod.rs:139) 와 **동일 상수**를 공유하도록 통합(매직 스트링 중복 제거).

### 3.4 S3-4: 인라인 서식 타입 계약

> 상세 포함/제외 결정은 §4. 여기서는 **타입 계약만** 확정한다. 이 타입은 S3-2 에서 파이프라인 운반용으로 먼저 도입된다.

```rust
/// PDF 인라인 서식 (AST SpanAttr → PDF 스타일 매핑 결과).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PdfStyle {
    pub bold: bool,
    pub italic: bool,
    /// 반영 대상 색상(있다면). printpdf Rgb 로 정규화된 값.
    pub color: Option<printpdf::Rgb>,
}

/// 서식이 적용된 텍스트 조각 (줄바꿈 전 논리 런).
#[derive(Debug, Clone)]
pub struct PdfRun {
    pub text: String,
    pub style: PdfStyle,
    /// 런에 개별 지정된 폰트 크기(없으면 블록 기본값 사용) — None 허용.
    pub font_size_pt: Option<f32>,
}

/// 하나의 논리적 라인 = 다중 런.
#[derive(Debug, Clone)]
pub struct PdfLine {
    pub runs: Vec<PdfRun>,
}
```

> **D1=A 확정 연계(Bold/Italic face 선택):** `PdfStyle.bold`/`PdfStyle.italic` 는 런 렌더 시
> `Op::SetFont` 로 **face 를 전환**하는 데 사용된다. 렌더러는 기본(Regular) 폰트에 더해
> Bold/Italic face 핸들을 보유하며,
> - `bold=true` → Bold face 핸들로 `Op::SetFont` (face 부재 시 **무음 Regular 폴백**),
> - `italic=true` → Italic face 핸들로 전환하되 **Latin 한정** (CJK 이탤릭 face 부재 → Regular 유지,
>   [`LANGUAGE_SPEC.md`](docs/LANGUAGE_SPEC.md:98) §2.2 "CJK 이탤릭 미지원" 정합).
>
> face 탐색은 §4.1 및 D4(§6.1) `config.rs` 필드/접미사 폴백 계약을 따른다.

**`SpanAttr` → `PdfStyle` 매핑 계약:**

| `SpanAttr` ([`pgml/src/lexer/mod.rs:12`](pgml/src/lexer/mod.rs:12)) | `PdfStyle` 반영 | S3-4 범위 |
|---|---|:---:|
| `Bold` | `bold = true` | 포함(§4) |
| `Italic` | `italic = true` | 포함(§4, Latin 한정) |
| `Color(ColorVal)` | `color = Some(rgb)` | 포함 |
| `Underline` | (미반영) | 제외 |
| `Strikethrough` | (미반영) | 제외 |
| `Highlight` | (미반영) | 제외 |
| `FootnoteRef(_)` | (미반영) | 제외 |
| `Link(_)` / `Image{..}` | (미반영) | 제외(스펙 예약) |

- 색상 정규화: `ColorVal::Named/Hex/Rgb/Cmyk` → `printpdf::Rgb` 로 변환하는 단일 헬퍼 `fn colorval_to_rgb(v: &ColorVal) -> Option<printpdf::Rgb>` 를 `pdf_renderer.rs` 내부에 둔다(HTML/Markdown 렌더러와 동일한 명명색 확장 규칙 재사용 검토는 §6 R3).

---

## 4. S3-4 스펙 결정 — PDF 인라인 서식 범위

### 4.1 결정 요약

| 서식 | 이번 스프린트(Sprint 3) | 근거 |
|---|:---:|---|
| **Color** (`[C=...]`) | ✅ **구현** | printpdf 의 텍스트 채움색 Op 로 낮은 비용·낮은 위험도 구현 가능. AST `SpanAttr::Color` 는 파서가 이미 생성한다([`inline.rs`](pgml/src/parser/inline.rs)). |
| **Bold** (`[B]`) | ✅ **구현 (D1=A 확정, face 선택)** | 기본(Regular) 폰트에 더해 Bold face 를 추가 로드하여 `Op::SetFont` 로 전환. face 미존재 시 Regular 로 **무음 폴백**(무크래시·무왜곡). face 경로는 D4(§6.1) `config.rs` 계약. |
| **Italic** (`[I]`) | ✅ **구현 (D1=A 확정, Latin 한정, face 선택)** | Italic face 로드 시 적용, CJK 는 이탤릭 face 부재로 Regular 유지 — 이는 [`LANGUAGE_SPEC.md`](docs/LANGUAGE_SPEC.md:98) §2.2의 "CJK 이탤릭 미지원" 확정 사항과 일치(거짓 렌더 회피). |
| Underline (`[U]`) | ⛔ **제외 (Sprint 5 위임)** | 선 드로잉은 가능하나 이번 스프린트 완료 기준 4개(§1.3)에 미포함. 범위 최소화. |
| Strikethrough (`[CL]`) | ⛔ **제외 (Sprint 5 위임)** | 상동. |
| Highlight (`[HL]`) | ⛔ **제외 (Sprint 5 위임)** | 배경 채움 + 텍스트 오버레이로 복잡도 증가. 완료 기준 미포함. |
| FootnoteRef / Link / Image | ⛔ **제외** | PDF 각주/링크는 별도 백로그. Link/Image 는 스펙 예약 상태. |

### 4.2 결정 근거(요약)

1. **완료 기준 정합:** §1.3의 4개 기준 어디에도 "인라인 서식"이 없다. 따라서 S3-4의 1차 산출물은 **범위 확정(스펙)** 이며, 최소 구현(Color + Bold + Latin Italic)으로 파이프라인을 열어둔다.
2. **파이프라인 선행:** S3-2가 도입하는 `PdfLine`/`PdfRun` 이 서식을 운반하지 않으면 S3-4에서 파이프라인을 재설계해야 한다 → S3-4의 **타입을 S3-2에서 선도입**(§3.4)하여 재작업을 방지.
3. **무손실·무왜곡:** `Italic` 을 유니코드 치환(`to_unicode_italic`)으로 흉내내지 않는다. 이는 Sprint 4/Phase 6의 `ux-002`가 폐기 대상으로 지정한 방식([`kanban_hotfix.md`](kanban_hotfix.md:42))과 동일 원칙(데이터 무결성 유지).
4. **D1=A 확정 · E1c 시너지:** 추가 face 로드는 S3-5의 내장 압축 폰트(Regular + Bold)와 결합하여, 시스템 Bold face 부재 환경에서도 내장 Bold 로 서식을 유지한다. Italic 은 CJK face 부재로 Latin 한정이나, 이는 거짓 렌더를 회피하는 스펙 정합(§2.2) 선택이다.

### 4.3 스펙 문서 갱신 항목 (문서만; 실제 수정은 Code/후속 위임)

| 대상 문서 | 갱신 항목 | 담당 |
|---|---|---|
| [`docs/LANGUAGE_SPEC.md`](docs/LANGUAGE_SPEC.md) | §2 인라인 요소에 **PDF 출력 반영 현황** 표 추가(Color/Bold/Latin Italic 반영, Underline/Strikethrough/Highlight 미반영=차기). §2.2 CJK 이탤릭 참고에 "PDF는 Italic face 부재 시 Regular 유지" 명시. | Code(문서 커밋) or 후속 |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Renderer Layer 설명에 PDF 파이프라인(래핑/표 그리드/폰트 진단) 1문단 추가. `pdf_exporter.rs` 항목 **삭제**(S3-1 반영, [§51-81 라인](docs/ARCHITECTURE.md:79)). | Code |
| [`docs/API.md`](docs/API.md) | `PdfRenderer::render_with_outcome`/`PdfRenderOutcome`/`FontStatus`/`PdfStyle` 공개 API 추가. | Code |
| 본 SDD | 결정 확정 기록(본 §4) | (완료) |

---

## 5. 작업별 Exit Condition (검증 기준)

> **공통(모든 작업):** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets` → **경고 0**, 테스트 전체 통과.

### S3-1 Exit Condition
- [ ] [`handle_export_pdf()`](pgml_editor/src/handlers/file.rs:115)가 레거시 `export_to_pdf` 대신 [`PdfRenderer`](pgml_editor/src/pdf_renderer.rs:16) 를 호출한다.
- [ ] `pdf_exporter.rs` 파일이 **삭제**되었고, [`lib.rs`](pgml_editor/src/lib.rs:28) 의 `pub mod pdf_exporter;` 가 제거되었다.
- [ ] 저장소 전체에서 `export_to_pdf` / `pdf_exporter` 참조가 **0건**(`search_files` 기준).
- [ ] 파싱 실패 시 파일이 생성되지 않고 한글 토스트가 표시된다.
- [ ] 신규 테스트: 파싱 가능 문서 → `PdfRenderer.render_with_outcome` 가 `%PDF` 시그니처 바이트를 반환.
- [ ] 완료 기준 ① (단일 경로) 충족.

### S3-2 Exit Condition
- [ ] `CONTENT_WIDTH_MM`(170mm) 초과 텍스트가 **여러 라인으로 분할**되어 표시된다(절단 없음). → 기준 ②
- [ ] 공백 없는 긴 CJK 문자열도 문자 단위로 래핑된다.
- [ ] 표가 단일 `\t` 조인이 아니라 **열별 x 좌표**로 그려져 열이 정렬된다. 모든 행이 동일 `col_widths_mm` 사용. → 기준 ③(정렬)
- [ ] 시스템 CJK 폰트 로드 성공 시 한글이 정상 출력되고 `FontStatus::External` 이 반환된다. → 기준 ③(한글)
- [ ] 폰트 폴백 시 `FontStatus::FallbackBuiltin` 이 반환되고 UI가 **한글 폰트 경고 토스트**를 띄운다.
- [ ] 신규 단위 테스트(UPM): `FontMetrics::char_advance_units`가 한글/CJK 전각=1000, 그 외=500, 제어문자=0 을 반환한다.
- [ ] 신규 경계 테스트(UPM): `max_units` **정확 일치 · 1단위 초과 · 공백 토큰 · 빈 입력** 케이스에서 래핑 결과 폭이 A4 가용폭(170mm)을 **초과하지 않는다**(과대추정 편향 검증). 누적 `i32`는 단조 증가한다.
- [ ] `units_to_mm` 라인당 1회 환산 계약 준수(래핑 루프 내 문자별 반복 환산 없음).
- [ ] 신규 테스트: 표 2열 이상에서 각 행의 그리드 x 좌표가 동일.

### S3-3 Exit Condition
- [ ] `Untitled.pgml` 상태에서 `handle_save()` 호출 시 rfd 저장 다이얼로그가 뜨고, 저장 후 `file_name` 이 갱신된다. → 기준 ④
- [ ] 비-`Untitled` 파일은 기존처럼 다이얼로그 없이 저장된다.
- [ ] 단위 테스트: `handle_save` 리디렉션 판정 함수(순수 함수로 분리 시) 또는 통합 시나리오로 검증.

### S3-4 Exit Condition
- [ ] `PdfStyle`/`PdfRun`/`PdfLine` 타입이 §3.4 계약대로 정의되고 S3-2 파이프라인이 이를 운반한다.
- [ ] `Color` 서식이 적용된 런이 채움색으로 렌더링된다(회귀 테스트: 색상 Op 존재).
- [ ] `Bold`/`Italic` 은 face 존재 시 `Op::SetFont` 전환, 부재 시 Regular 폴백(무크래시).
- [ ] 제외 범위(Underline/Strikethrough/Highlight/FootnoteRef/Link/Image)는 **무시되되 크래시하지 않는다**(기존 `_ =>` 처리 유지).
- [ ] 스펙 문서 갱신 목록(§4.3)이 반영되었거나 후속 태스크로 명시 위임되었다.

### S3-5 Exit Condition

> **구현 기록(`pgml-pdf-004`, 완료):** 아래 체크박스 중 **자동 테스트로 검증된 항목만** ✅ 로 표기했다.
> 게이트: `cargo build --workspace` 경고 0 · `cargo test --workspace` **381 passed / 0 failed** ·
> `cargo clippy --workspace --all-targets -- -D warnings` 경고 0.
> 육안 확인이 필요한 항목(한글 글리프 실표시·About 오버레이 실표시)은 **미검증으로 남긴다**(GUI 수동 검증 승계).

- [x] **시스템 폰트 존재 시** `FontStatus::External(path)` 반환 + **압축 해제 미수행**(§3.2 계약 ①) — 내장 데이터는 읽지 않는다. → `test_lazy_embedded_resolution_skipped_when_system_font_present` (해제 클로저 호출 0회 단언)
- [x] **시스템 폰트 전무 시** 내장 xz 를 메모리에서만 해제하여 `FontStatus::Embedded` 반환. → `test_embedded_fallback_when_no_system_fonts`
  - 한글 **글리프 육안 출력**은 미검증(자동 판정 불가) — GUI 수동 검증 항목으로 승계.
- [x] **디스크 파일 미생성 검증:** export 전후로 임시 디렉터리에 파일이 생성되지 않는다(임시파일 포함 0건). → `test_embedded_render_creates_no_disk_files`
- [x] 내장 해제 실패를 강제한 테스트에서만 `FontStatus::FallbackBuiltin` 이 발생한다. → `test_fallback_builtin_only_when_embedded_decompression_fails`
  - 경고 토스트 배선은 기존 `handlers/file.rs` 의 `matches!(outcome.font, FontStatus::FallbackBuiltin)` 경로를 그대로 사용한다.
- [x] 내장 해제는 PDF export 시점에만(시스템 폰트 부재 시에만) 수행된다(Lazy 검증; 조기 해제 없음). → 상동(Lazy) 테스트 + `OnceLock` 메모리 캐시
- [x] 라이선스 고지: `THIRD_PARTY_NOTICES`(OFL 1.1 전문) · About 오버레이(메뉴 → 정보 / 라이선스) · PDF `Info` dict(`Producer`/`Creator`/`Subject`/`Keywords`) 존재.
  - `test_rendered_pdf_carries_font_copyright_metadata` 가 PDF 를 파서로 되읽어 4필드를 단언한다.
  - About 오버레이의 **실표시**는 미검증(GUI), `i18n_sweep`/`slint_smoke` 로 문자열 결선만 고정.
  - (선택) 우하단 ≤8pt 푸터는 **미채택**(선택 항목 — Info dict 고지로 의무 충족).
- [ ] 완료 기준 ③(한글 폰트 정상 출력)이 **시스템 폰트 부재 환경에서도** 충족된다. — *글리프 육안 확인 대기*

---

## 6. 리스크 및 미결정 사항

### 6.1 확정된 사용자 결정 (SSOT)

> 아래 D1~D4 는 본 개정에서 **잠정 → 확정**되었다(이번 개정의 SSOT). Code 모드는 이를 전제로 구현한다.

| # | 항목 | 확정 결과 | 근거/비고 |
|:--:|------|------|------|
| **D1** | S3-4 Bold/Italic 구현 방식 | **(A) 확정** — 추가 폰트 face 로드 + `Op::SetFont` 전환. face 부재 시 무음 Regular 폴백. Italic 은 Latin 한정(CJK 이탤릭 없음, [`LANGUAGE_SPEC.md`](docs/LANGUAGE_SPEC.md:98) §2.2 정합). | §3.4 / §4.1 |
| **D2** | 폭 측정 단위 | **UPM(per-mille 정수)로 교체 확정** — `char_advance_units() -> i32`(1000 em 기준), 누적 `i32`, 라인당 1회 mm 환산. 과대추정 편향으로 기준 ② 구조적 보장. | §3.2 (구 `char_advance_em`/`text_width_mm` f32/em 계약 폐기) |
| **D3** | 폴백 시 정책 | **(A) 확정** — 폰트 폴백 시 한글 경고 토스트 후 계속 출력. 단 E1c 도입으로 기본 폴백이 `Embedded` 로 승격되어 두부 시나리오가 사실상 소멸. | §3.1 / §3.2 |
| **D4** | `config.rs` Bold/Italic face | **하이브리드(B+) 확정** — `bold_font_paths`/`italic_font_paths` 명시 필드 + `#[serde(default)]` 추가(구 `.preferences` 파싱 실패 방지 필수), 필드가 비면 접미사 탐색(Bold/Italic 형제 파일)을 폴백으로 사용. OS별 기본값 함수 갱신 포함. | §8.1 (config.rs 행) |
| **E1c** | 폰트 내장 방식 | **압축 내장 확정(S3-5)** — Nanum Gothic Regular+Bold 를 `xz` 사전압축 후 assets 커밋, `include_bytes!` 로 내장. 해석 순서 §3.2 준수(무디스크). | §3.2 / §7.1 |
| **E4** | 서브셋·fonttools | **미채택** — `pyftsubset`/fontTools 도구 미설치 확인. 서브셋 미수행, 대신 사전 `xz` 압축으로 크기 완화. | §6.2 R9 |

### 6.2 기술 리스크 (사용자 결정 불필요)

| # | 리스크 | 영향 | 완화 |
|:--:|--------|:---:|------|
| R1 | printpdf 0.10 의 선/도형 Op variant 명 불확실 | 표 그리드 구현 | Code 착수 시 `cargo doc -p printpdf` 로 정확한 Op 확인(§3.2 표 폭 산정 알고리즘 각주) |
| R2 | 외부 폰트 subsetting/임베딩 실패 시 한글 깨짐 | 기준 ③ | `FontStatus` 진단 + 토스트(가시화), 로드 성공 케이스를 테스트 픽스처로 고정 |
| R3 | `ColorVal::Named` 의 한글 색상명 매핑이 렌더러마다 중복 | 유지보수 | `colorval_to_rgb` 단일 헬퍼로 통합, 향후 `pgml` 코어 승격 검토(Sprint 5) |
| R4 | [`legacy_renderer.rs`](pgml_editor/src/legacy_renderer.rs:3) 는 "수정 금지"이나 참조 잔존 여부 불명 | cleanup-001 범위 | S3-1/3은 미접촉. cleanup-001 착수 시 `find_referencing_symbols` 로 실제 사용 확인 후 판단 |
| R5 | 표 행 높이 계산과 페이지 분할 경계 상호작용 | 표가 페이지를 넘을 때 깨짐 | 표 블록을 원자적으로 처리하되, 초과 시 다음 페이지로 이동(중간 절단 금지) |
| R6 | 내장 압축 해제 크레이트 선택 미정(`xz2`/`lzma-rs`/`zstd`) 및 무결성(CRC) 옵션 | 내장 폰트 해제 실패 시 `FallbackBuiltin` | 후보 비교 후 **권장 1개 선정**(§6.3). CRC 무결성 옵션 병기. |
| R7 | printpdf 0.10 메타데이터(Info/XMP) API 실현성 불확실 | 라이선스 고지(메타데이터 경로) | Code 착수 시 `cargo doc -p printpdf` 로 Info/XMP dict 설정 API 확인. 미지원 시 Producer 문자열 + 문서 푸터로 대체. |
| R8 | OFL 의무(저작권 고지·라이선스 동봉) 및 RFN | 라이선스 컴플라이언스 | About 메뉴에 OFL 전문/링크, `THIRD_PARTY_NOTICES`, PDF 메타데이터에 저작권 표기. 나눔은 RFN **미지정**(개조 허용)이나 보수적 표기 유지. |
| R9 | E4(서브셋·fonttools) 미채택 — `pyftsubset`/fontTools 미설치 | 폰트 임베딩 크기 | 서브셋 미수행. 대신 사전 `xz` 압축으로 크기 완화(릴리스 바이너리 36.1 MiB 대비 상대적 부담). E4 는 명시적 범위 외. |
| R10 | 다운로드 없는 사전압축 커밋 절차(재현성) | 자산 재현성 | `xz` 로 사전압축한 `.ttf.xz` 를 assets 에 커밋. 압축 명령·도구 버전·해시를 `THIRD_PARTY_NOTICES`/커밋 주석에 기록하여 재현 가능케 한다. |

### 6.3 내장 압축 해제 크레이트 권장 (R6 해소)

| 후보 | 특징 | 무결성 | 비고 |
|------|------|--------|------|
| **`lzma-rs`** | **순수 Rust** xz/LZMA 디코더, C 툴체인 의존 없음 | xz 컨테이너 CRC 검사 지원 | **권장** — 크로스 컴파일·빌드 단순성, 의존성 격리 |
| `xz2` | liblzma 바인딩(성능 우수) | CRC 지원 | C 의존(lzma-sys). 성능이 병목일 때 대안 |
| `zstd` | 초고속, 압축률은 xz 대비 낮음 | xxHash | 사전압축을 zstd 로 바꿔야 하는 트레이드오프 |

> **권장 = `lzma-rs`** (순수 Rust, 무 C 의존). 사전압축은 `xz`(존재 확인됨) 사용, 해제는 `lzma-rs` 로 메모리 내 수행(무디스크). CRC 무결성 실패는 §3.2 해석 순서 ③ → `FallbackBuiltin` 경로로 수렴.

---

## 7. 칸반 반영 제안

> `.ai` 없이 [`kanban.md`](kanban.md) 에 Sprint 3 섹션을 추가한다(Sprint 1/2 섹션 선례 [`kanban.md`](kanban.md:835) 참조). 동시에 [`kanban_hotfix.md`](kanban_hotfix.md) 의 해당 3건을 "Sprint 3 로 이관" 표기하고, [`kanban.md`](kanban.md:177) `cleanup-001` 의 `export_to_pdf` 항목을 제거(§2.3).

### 7.1 `kanban.md` 추가 카드 목록

| ID | 제목 | 상태 (제안) |
|:---|:---|:---:|
| `pgml-hotfix-pdf-001` | PDF 단일 경로 교체 + `pdf_exporter.rs` 제거 (S3-1) | `[To Do]` |
| `pgml-hotfix-pdf-002` | PDF 레이아웃: 자동 래핑 / 표 그리드 / 폰트 토스트 (S3-2) | `[To Do]` |
| `pgml-hotfix-ux-001` | `Untitled.pgml` 저장 → Save As 유도 (S3-3) | `[To Do]` |
| `pgml-pdf-003` | PDF 인라인 서식 범위 확정 + Color/Bold/Latin-Italic 반영 (S3-4) | `[To Do]` |
| `pgml-pdf-004` | 앱 내장 압축 CJK 폰트 폴백 + 라이선스 고지(`THIRD_PARTY_NOTICES`/About/PDF 메타데이터) (S3-5) | `[To Do]` |

> **WIP=1:** 위 카드는 백로그 표기이며, 착수 시 1건만 `[In Progress]` 로 승격, 완료 시 보드에서 삭제(Vaporization).

### 7.2 상호 문서 반영

- [`kanban_hotfix.md`](kanban_hotfix.md:11) 표: `pdf-001/002`, `ux-001` 상태를 "Sprint 3 이관"으로 표기(권장).
- [`kanban.md`](kanban.md:177) `cleanup-001` 할일 1번: `export_to_pdf` 제거 → 삭제(S3-1 소유 확정).
- 신규 카드 `pgml-pdf-004`(S3-5): 앱 내장 압축 CJK 폰트 폴백 + 라이선스 고지. 착수 시 `THIRD_PARTY_NOTICES` 및 About UI 갱신을 함께 처리.

```mermaid
flowchart LR
    K1[kanban hotfix 3건] -->|이관| S3[Sprint 3 섹션]
    C1[cleanup-001 export_to_pdf 항목] -->|소유권 이전| S31[S3-1]
    S31 --> CLEAN[cleanup-001 나머지 레거시 정리]
```

---

## 8. 부록

### 8.1 변경 파일 요약

| 파일 | S3-1 | S3-2 | S3-3 | S3-4 | S3-5 |
|---|:--:|:--:|:--:|:--:|:--:|
| [`pgml_editor/src/handlers/file.rs`](pgml_editor/src/handlers/file.rs) | ✏️ 수정 | — | ✏️ 수정 | — | — |
| [`pgml_editor/src/pdf_renderer.rs`](pgml_editor/src/pdf_renderer.rs) | ✏️ 수정 | ✏️ 수정 | — | ✏️ 수정 | ✏️ 수정(내장 폰트 해석) |
| [`pgml_editor/src/pdf_exporter.rs`](pgml_editor/src/pdf_exporter.rs) | ❌ 삭제 | — | — | — | — |
| [`pgml_editor/src/lib.rs`](pgml_editor/src/lib.rs) | ✏️ 수정 | — | — | — | — |
| [`pgml_editor/src/handlers/mod.rs`](pgml_editor/src/handlers/mod.rs) | — | — | ✏️ 수정(상수 통합) | — | — |
| [`pgml_editor/src/config.rs`](pgml_editor/src/config.rs) | — | — | — | ✏️ (D4 확정: `bold_font_paths`/`italic_font_paths` + `#[serde(default)]`) | — |
| [`pgml_editor/Cargo.toml`](pgml_editor/Cargo.toml) | — | — | — | — | ✏️ (압축 해제 크레이트 추가: §6.3) |
| `pgml_editor/assets/fonts/NanumGothic.ttf.xz` | — | — | — | — | ➕ 신규(사전압축 커밋) |
| `pgml_editor/assets/fonts/NanumGothicBold.ttf.xz` | — | — | — | — | ➕ 신규(사전압축 커밋) |
| `THIRD_PARTY_NOTICES` (신규 문서) | — | — | — | — | ➕ 신규(OFL 저작권 고지·RFN 주의) |
| [`pgml_editor/ui/editor.slint`](pgml_editor/ui/editor.slint) (About UI) | — | — | — | — | ✏️ 수정(저작권 + OFL 전문/링크) |
| [`docs/LANGUAGE_SPEC.md`](docs/LANGUAGE_SPEC.md) / [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) / [`docs/API.md`](docs/API.md) | ✏️(ARCH) | — | — | ✏️ | ✏️ (FontStatus/FontMetrics UPM/내장 폰트) |

### 8.2 SSOT 동결 목록 (Code 모드 준수 항목)

1. §3.2 상수 5종 및 `FontStatus`(External / Embedded / FallbackBuiltin 3분기) / `PdfRenderOutcome` / `PdfTableLayout` / `PdfCellLayout`.
2. §3.2 폰트 해석 순서 계약(① 시스템 → `External`, ② 내장 메모리 해제 → `Embedded`, ③ 예외 → `FallbackBuiltin`) + **no-disk / Lazy invariant**.
3. §3.2 `FontMetrics::char_advance_units`(1000 em per-mille 정수) / `units_to_mm`(라인당 1회) 및 `wrap_text_mm`(`max_units` 기반 정수 누적) 계약.
4. §3.2 `render_with_outcome` (inherent) + `Renderer::render` 위임 불변식.
5. §3.4 `PdfStyle`/`PdfRun`/`PdfLine` + `SpanAttr → PdfStyle` 매핑표 + Bold/Italic face 선택 연계.
6. §3.3 `UNTITLED_FILE_NAME` 상수 공유.
7. §6.1 D1~D4 및 E1c/E4 확정값, §6.3 압축 크레이트 권장(`lzma-rs`).
