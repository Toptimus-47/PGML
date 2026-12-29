# Sprint 5 결정 기록 — 표현 완성 (ADR-S5)

> **문서 유형:** Sprint 결정 기록(Decision Record) + 구현 계약(SSOT)
>
> **출처:** [`plans/sprint5_decision_dashboard.html`](sprint5_decision_dashboard.html) — 사용자 확정 `Sprint5 D1=A D2=A`
>
> **상위 문서:** [`plans/sprint_roadmap.md`](sprint_roadmap.md:129) Sprint 5 — 표현 완성
>
> **공통 검증 명령:** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets` (경고 0, 테스트 전체 통과)
>
> **WIP = 1:** `S5-1` → `S5-9` 순차 진행, 완료분은 칸반에서 즉시 제거(Vaporization).
>
> **원칙:** 본 문서 §2의 계약이 이번 스프린트의 단일 진실 원천이다. Code 모드는 시그니처·상수·불변식을 그대로 구현하며, 변경이 필요하면 본 문서를 먼저 개정한다.

---

## 1. 확정 요약 (2/2 = A안, 나머지 4건 고정 A)

| # | 결정 | 확정 | 한 줄 요약 |
|:--:|------|:--:|------|
| D1 | SpanData 계약 확장 | **A** | 코어 `pgml::span::SpanData`에 `highlight`·`footnote` 필드 추가 (SSOT 유지) |
| D2 | 미리보기 줄바꿈 | **A** | Rust 사전 계산 래핑 → `WrappedRow` 배열을 Slint에 전달 |

**고정 A안(재론 없음)**

| # | 항목 | 확정 내용 |
|:--:|------|------|
| F1 | UIRenderer 이중 경로 | `render_with_raw_lines()` 단일 진입점, AST-only 경로 삭제 |
| F2 | HTML/Markdown 내보내기 | `handle_export_pdf()` 패턴 복제 + 메뉴 2항목 |
| F3 | Markdown 정확성 | 문서 단위 각주 라벨 맵 + 이스케이프 + HL/Color 인라인 HTML |
| F4 | 표시 우선순위 | 하이라이트/각주는 미리보기 라인과 표 셀에 동일 규칙 |

**기각된 대안(B)과 기각 사유**

| # | B안 | 기각 사유 |
|:--:|------|------|
| D1 | 편집기 전용 `UiSpan` 래퍼 | `InlineSpan → SpanData → UiSpan` 3단 변환, 표 셀 경로 중복, SSOT 이원화 |
| D2 | 단일 `Text` + 네이티브 `word-wrap` | 혼합 서식 라인에서 스타일 손실(회귀), 하이라이트 배경·각주 상단첨자 렌더 불가로 D1과 상충 |

---

## 2. 구현 계약 (SSOT 동결 목록)

### 2.1 D1 — `SpanData` 확장 (코어 계약)

```rust
// pgml/src/span.rs
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SpanData {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub has_color: bool,
    pub color: String,
    /// `[HL]` 강조. 색상(`has_color`)과 독립이다.
    #[serde(default)]
    pub highlight: bool,
    /// 각주 참조 번호(1-based). 참조가 없으면 `None`.
    #[serde(default)]
    pub footnote: Option<u32>,
}
```

**불변식(계약)**

1. `SpanAttr::Highlight` 가 있으면 `highlight == true`, 없으면 `false`.
2. `SpanAttr::FootnoteRef(n)` 이 있으면 `footnote == Some(n)`, 없으면 `None`.
3. `text` 는 **원문 그대로**다(ADR-004 G7 — 렌더러 치환 금지).

> **개정 (D1=A — 각주 본문 인라인 표시):** `footnote` 는 이제 **두 종류의 스팬**에 실린다.
> - **마커 스팬**: `text == ""`, `footnote == Some(n)` — 파서가 만드는 원형(위 2번).
> - **본문 스팬**: `text == " " + 각주 본문`, `footnote == Some(n)` — 편집기 표시 파생 스팬
>   (`UIRenderer::attach_footnote_bodies`). 원문은 변경되지 않는다(G7 유지).
>
> 표시 계층은 **`text` 유무**로 둘을 구분한다(마커 = `[n]` 상단첨자, 본문 = 작은 글씨·보조 색).
> 이 규칙이 `SpanData` 필드 추가를 대신하므로 스키마 변경은 없다.
> 근거·대안 비교: [`plans/remaining_work_plan.md`](remaining_work_plan.md) §1.
4. `serde(default)` 로 구버전 직렬화 데이터와 하위호환한다(필드 부재 시 `false`/`None`).

**전파 지점 전수(누락 금지)**

| # | 위치 | 변경 |
|:--:|------|------|
| 1 | [`inline_spans_to_span_data()`](../pgml_editor/src/ui_renderer.rs:208) | `Highlight`/`FootnoteRef` 분기에서 값 채움 |
| 2 | [`editor_adapter.rs`](../pgml_editor/src/editor_adapter.rs) 본문 span 변환 | Slint `SpanData` 로 전달 |
| 3 | [`editor_adapter.rs`](../pgml_editor/src/editor_adapter.rs) 표 셀 span 변환 | 동일 |
| 4 | [`pgml_editor/ui/types.slint`](../pgml_editor/ui/types.slint:4) | `highlight: bool`, `footnote: int` 추가 |
| 5 | [`docs/API.md`](../docs/API.md) | `SpanData` 필드 문서 갱신 |

> **Slint 센티널:** Slint 에는 optional int 가 없으므로 `footnote: int` 에서 **0 = 참조 없음**으로 표현한다. Rust → Slint 변환 시 `span.footnote.unwrap_or(0) as i32`.

### 2.2 D2 — 사전 계산 래핑

```rust
// pgml_editor/src/wrap.rs (신규)
/// 한 시각 행(래핑 단위). Slint `WrappedRow` 와 1:1 대응.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrappedRow {
    pub spans: Vec<pgml::span::SpanData>,
}

/// 초기 행 예산(문자 셀 단위). 후속 과제에서 실측 폭으로 정교화한다.
pub(crate) const WRAP_CHARS_PER_ROW: usize = 80;

/// 문자 1개의 셀 폭. 한글·CJK = 2, 탭 = 4, 그 외 = 1.
const fn char_cells(c: char) -> usize;

/// 논리 라인의 span 목록을 시각 행 목록으로 분할한다.
pub fn wrap_spans(spans: &[pgml::span::SpanData], budget: usize) -> Vec<WrappedRow>;
```

**불변식(계약)**

1. **문자 보존:** 모든 입력 문자가 정확히 한 행에 한 번만 나타난다(분실·중복 0). 행들을 이어 붙이면 원본 `text` 연결과 일치한다.
2. **분할 단위:** span 경계와 **문자 경계** 양쪽을 지원한다(긴 단일 span 도 잘라야 한다). UTF-8 바이트 절단은 금지한다.
3. **스타일 복제:** 하나의 span 이 여러 행으로 쪼개지면 각 조각은 동일한 스타일 필드(굵게/이탤릭/밑줄/취소선/색/하이라이트/각주)를 갖는다.
4. **예산 초과 문자:** 단일 문자 셀이 `budget` 보다 크면 그 문자만 단독으로 한 행에 배치한다(무한 루프 금지).
5. **빈 라인:** `spans` 가 비면 `vec![WrappedRow { spans: vec![] }]` 1행을 반환해 라인 높이를 유지한다.
6. **논리 라인 불변:** 래핑은 파생 데이터다. `ProcessedLine` 1개 = raw 1줄 매핑은 그대로 유지한다(줄 번호/캐럿 매핑 보존).
7. **원본 보존:** `ProcessedLine.spans` 와 `clean_text` 는 변경하지 않는다. 래핑 결과는 별도 필드로 전달한다.
8. **깊이 반영 예산 (ADR-S6F §3.2 부록):** 호출 예산은 `budget = 80 − 2 × indent_level` (하한 **20**)로 계산한다. `indent_level = 0` 의 예산은 종전과 같은 80 이므로 본 조항 추가는 기존 동작을 바꾸지 않는다. `wrap_spans(spans, budget)` 시그니처는 **불변**이며, 예산 산출 책임은 호출 지점(어댑터)에 있다.

**Slint 전달 형식**

```slint
// pgml_editor/ui/types.slint
export struct WrappedRow { spans: [SpanData] }

// editor.slint LineData
wrapped-rows: [WrappedRow],
```

> **근거:** `[[SpanData]]` 중첩 배열 전송은 Slint 버전 의존 위험이 있어, **구조체 안에 배열**을 두는 형태로 동결한다. Slint 는 구조체 필드의 배열을 안정적으로 지원한다.

### 2.3 F1 — UIRenderer 단일 경로 (✅ S5-2 구현 완료)

- [`render_with_raw_lines()`](../pgml_editor/src/ui_renderer.rs:38)가 **유일한 공개 렌더 경로**다.
- 삭제: `impl Renderer for UIRenderer`, [`ui::block_to_lines`](../pgml_editor/src/ui/mod.rs), 6개 모듈의 `*_to_lines`(heading/list/code/quote/misc/table).
- 테스트는 raw-aware 경로로 이관: 단위 테스트는 블록 점유 라인 수만큼 더미 raw_lines 를 합성하고, 통합 테스트는 소스 라인을 그대로 전달한다.
- **계약:** `ProcessedLine` 생성 규칙은 한 곳(`ui_renderer` + `ui::render_block_with_raw`)에만 존재한다.

### 2.4 F2 — HTML/Markdown 내보내기 배선

```rust
// pgml_editor/src/handlers/file.rs
pub(crate) fn handle_export_html(&self);      // .html 저장
pub(crate) fn handle_export_markdown(&self);  // .md 저장
```

- **패턴:** [`handle_export_pdf()`](../pgml_editor/src/handlers/file.rs:160) 복제 — rfd `save_file()` → `parse_pgml()` → 렌더러 `render()` → `std::fs::write()` → 토스트.
- **실패 처리:** 파싱 오류 시 파일을 만들지 않고 한글 토스트(`…내보내기 실패: 파싱 오류 — {e}`). 쓰기 실패도 토스트.
- **UI 배선 3곳:** `MainWindow` 콜백 선언(`export-html-requested`, `export-markdown-requested`), 핸들러 등록([`handlers/mod.rs`](../pgml_editor/src/handlers/mod.rs)), 메뉴 항목 2개([`editor.slint`](../pgml_editor/ui/editor.slint:1309) PDF 항목 아래).

### 2.5 F3 — Markdown 정확성

1. **각주 라벨 맵:** 문서 순회 시 `Footnote` 블록에 1..n 순번을 부여하고, 본문 `FootnoteRef(n)` 을 동일 번호 라벨 `[^n]` 로 출력한다. 정의부도 `[^n]: …` 로 통일한다(현행 `label`/`"note"` 불일치 제거).
2. **이스케이프:** 표 셀의 `|` → `\|`, 인라인 특수문자(`*`, `_`, `` ` ``, `[`, `]`, `#`(행두), `<`, `>`)는 최소 규칙으로 이스케이프한다.
3. **미지원 속성 처리 변경:** `Highlight` → `<mark>…</mark>`, `Color` → `<span style="color:…">…</span>` 인라인 HTML 로 출력한다. 기존 `<!-- unsupported: … -->` 주석은 **제거**한다(Underline 이 이미 `<u>` 를 쓰는 전례와 일관).

### 2.6 F4 — 표시 우선순위

- 하이라이트: `PGMLRichLine` 의 span 뒤에 배경 `Rectangle`(스팬 폭·높이에 맞춤)을 `Theme` 토큰 색으로 그린다. 표 셀(`PGMLTable` → span 렌더)도 같은 규칙을 쓴다.
- 각주 마커: `footnote > 0` 인 span 에 대해 작은 폰트 + 음수 `y` 오프셋의 상단첨자 근사 `Text` 를 span 뒤에 붙인다(문자열은 `"[" + n + "]"`).

---

## 3. 작업 순서·의존성

```mermaid
flowchart TD
    A[S5-1 ADR-S5 및 SDD] --> B[S5-2 UIRenderer 단일화]
    B --> C[S5-3 SpanData 확장]
    C --> D[S5-4 하이라이트 UI]
    C --> E[S5-5 각주 마커 UI]
    D --> F[S5-6 래핑]
    E --> F
    F --> G[S5-7 내보내기 배선]
    G --> H[S5-8 Markdown 정확성]
    H --> I[S5-9 검증 및 문서 동기화]
```

- **B(S5-2) 선행:** AST-only 경로를 먼저 삭제해야 C(SpanData 확장)의 수정면적이 절반으로 줄어든다. **✅ 완료**.
- **C → D/E:** 두 표시 기능이 같은 계약(§2.1)에 의존하므로 확장 후 착수.
- **D/E → F:** `PGMLRichLine` 구조를 바꾸는 래핑은 하이라이트·각주 렌더가 확정된 뒤에 해야 재작업이 없다.
- **G/H:** 렌더러 계층만 건드리므로 후단.
- **I:** 문서(API/ARCHITECTURE/LANGUAGE_SPEC) 동기화와 회고.

## 4. 완료 기준 (Sprint 종합)

1. 각주 참조와 하이라이트가 미리보기(본문 + 표 셀)에 표시된다.
2. 긴 문단이 가로 오버플로 없이 래핑되고, **문자 보존 불변식**(§2.2-1)이 단위 테스트로 고정된다.
3. HTML/Markdown 내보내기가 메뉴에서 동작하고, 파싱 실패가 사용자에게 보인다.
4. Markdown 각주 정의/참조 라벨이 1:1 대응하고 표 파이프가 이스케이프된다.
5. `UIRenderer` 렌더 진입점이 하나로 유지된다(중복 경로 0).
6. `cargo build/test/clippy --workspace --all-targets` 전구간 통과, 경고 0.

## 5. 리스크

| # | 리스크 | 완화 |
|:--:|------|------|
| R1 | `SpanData` 필드 추가로 생성 지점 누락 | §2.1 전파 지점 5곳을 회귀 테스트로 고정(`SpanData` 리터럴은 컴파일 오류로 강제됨) |
| R2 | Slint `footnote: int` 센티널 혼동(0 vs 1-based) | 0 = 없음 규칙을 `types.slint` 주석 + 어댑터 테스트로 고정 |
| R3 | 래핑 폭 추정 오차(비례폰트) | `WRAP_CHARS_PER_ROW` 상수로 시작, 후속 실측 정교화(범위 외) |
| R4 | 래핑으로 표 셀 높이·열 정렬 회귀 | 표 셀은 래핑 적용 여부를 명시적으로 결정(초기: 셀 내부는 기존 규칙 유지) |
| R5 | Markdown 이스케이프 과잉으로 출력 가독성 저하 | 최소 규칙 목록을 SDD에 고정하고 골든 테스트로 비교 |
| R6 | 기존 사용자 문서의 미지원 속성 출력 변화(주석 제거) | 의도된 변경임을 `docs/API.md`·회고에 기록 |

---

## 6. 실행 상태

| ID | Task | 상태 | 검증 |
|:--|------|:--:|------|
| `S5-1` | ADR-S5 + Sprint 5 SDD | ✅ | 본 문서, `Documents/SDD_Sprint5_Expression_Completeness.md` (로컬 전용 · 저장소 미수록 — 커밋본 계약 정본은 본 문서) |
| `S5-2` | UIRenderer 단일 경로화 | ✅ | `cargo test --workspace` 169 통과, `clippy -D warnings` 경고 0 |
| `S5-6` | 미리보기 줄바꿈(D2=A) | ✅ | `wrap.rs` 단위 7 + `wrap_rows_test` 4, [`S5-6 기록`](#26-s5-6-구현-기록) |
| `S5-7` | HTML/Markdown 내보내기 배선(F2) | ✅ | `export_document()` 순수 코어 + 단위 3, 메뉴/콜백 2항목 |
| `S5-8` | Markdown 정확성(F3) | ✅ | 각주 순번 라벨·최소 이스케이프·HL/Color 인라인 HTML, 단위 6 신규 |
| `S5-9` | Sprint 5 검증 + 문서 동기화 | ✅ | `docs/API.md`(SpanData·WrappedRow·내보내기·Markdown 규칙), `docs/ARCHITECTURE.md`(래스터·데이터흐름), `Documents/Sprint5_Retrospective.md` (로컬 전용 · 저장소 미수록) |

### 2.6 S5-6 구현 기록 (D2=A 확정 구현)

- **신규:** [`pgml_editor/src/wrap.rs`](../pgml_editor/src/wrap.rs) — `WrappedRow { spans }`, `WRAP_CHARS_PER_ROW = 80`, `char_cells()`(한글/CJK=2, 탭=4, 그 외=1), `wrap_spans(spans, budget)`. §2.2 불변식 7개 전부 구현·테스트로 고정.
- **Slint:** `types.slint` 에 `WrappedRow` 추가, `LineData.wrapped-rows` 추가, `PGMLRichLine` 을 `PGMLSpanRun` + `PGMLWrappedRichLine`(VerticalLayout × 행별 HorizontalLayout) 로 대체.
- **어댑터:** `span_to_slint()` 헬퍼로 본문·래핑 행·표 셀 변환을 단일화(필드 누락 불가). 처리 정보가 없는 라인은 행을 만들지 않아 기존 빈-라인 렌더 경로를 보존.
- **표 셀:** 래핑 미적용(리스크 R4 초기 결정 유지).
- **검증:** `cargo build/test/clippy --workspace --all-targets` 통과, 경고 0 (S5-6 시점 183 테스트, 신규 11). GUI 실동작(래핑 폭 체감)은 미검증 — `S4-8` 수동 검증 항목에 승계. Sprint 최종 수치는 `Documents/Sprint5_Retrospective.md` §3 (로컬 전용 · 저장소 미수록) 기준 **191 테스트**이며, 커밋본 수치는 [`plans/project_backlog.md`](project_backlog.md) Sprint 5 절을 따른다.
