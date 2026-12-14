# Sprint 5 결정 대시보드 — 표현 완성

> **대상:** [`plans/sprint_roadmap.md`](sprint_roadmap.md:129) Sprint 5 — 표현 완성
> **선행:** Sprint 2·4 완료 (`S4-1`~`S4-7`), `S4-8`(GUI 수동 검증)은 미검증 승계
> **WIP:** 1 (태스크는 순차 처리, 완료분은 칸반에서 즉시 제거)
> **공통 검증:** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets` (경고 0)

---

## 0. 결정 범위

Sprint 5의 6개 작업 항목 중 **고위험 2건만** A/B 비교 대상으로 제시한다.
나머지 4건은 아래 **고정 A안**으로 확정하며, 이 대시보드에서 재론하지 않는다.

| 구분 | 항목 | 확정 내용 |
|:--:|------|------|
| 고정 | UIRenderer 이중 경로 단일화 | [`render_with_raw_lines()`](pgml_editor/src/ui_renderer.rs:38)를 **유일 진입점**으로 확정. AST-only 경로([`impl Renderer for UIRenderer`](pgml_editor/src/ui_renderer.rs:108) → [`ui::block_to_lines`](pgml_editor/src/ui/mod.rs:52) → 6개 `*_to_lines`)는 삭제하고 테스트를 `render_with_raw_lines` 로 이관 |
| 고정 | HTML/Markdown 내보내기 노출 | [`handle_export_pdf()`](pgml_editor/src/handlers/file.rs:160) 패턴 복제 — rfd 저장 대화상자 + AST 파싱 실패 시 한글 토스트 + 성공 토스트. `editor.slint` 메뉴에 2항목 추가 |
| 고정 | Markdown 정확성 | 문서 단위 **각주 라벨 맵(1..n)** 으로 정의/참조 통일([현행 불일치](pgml_editor/src/markdown_renderer.rs:144)), 표 셀 `\|` 및 인라인 특수문자 이스케이프, Highlight/Color 는 `<mark>` / `<span style>` 인라인 HTML 로 출력(현행 "unsupported" 주석 제거) |
| 고정 | 표시 우선순위 | 하이라이트/각주는 미리보기 라인([`PGMLRichLine`](pgml_editor/ui/editor.slint:53))과 표 셀([`SlintCell`](pgml_editor/ui/types.slint:15)) 양쪽에 동일 규칙 적용 |

**나머지 2건(D1·D2)은 아래에서 선택한다.**

현재 실측 상태(근거):

- [`inline_spans_to_span_data()`](pgml_editor/src/ui_renderer.rs:208)가 `SpanAttr::Highlight` 와 `SpanAttr::FootnoteRef` 를 **버린다** ([L227-230](pgml_editor/src/ui_renderer.rs:227)).
- 코어 [`SpanData`](pgml/src/span.rs:7)는 7개 필드(text/bold/italic/underline/strikethrough/has_color/color)만 가진다.
- [`PGMLRichLine`](pgml_editor/ui/editor.slint:53)은 `HorizontalLayout` 상속이며, [L152](pgml_editor/ui/editor.slint:152)에 "wrap 을 쓰면 컴파일 오류로 제거했다"는 기록이 남아 있다.

---

## D1 — SpanData 계약 확장 방식

**질문:** 하이라이트·각주 마커를 UI까지 전달할 때, 코어 타입 계약을 어떻게 다룰 것인가?

### A안 — 코어 `SpanData` 확장 (**권장**)

`pgml/src/span.rs` 의 `SpanData` 에 표시용 필드 2개를 추가하고, Slint·어댑터로 그대로 전파한다.

```rust
// pgml/src/span.rs (A안 계약 초안)
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SpanData {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub has_color: bool,
    pub color: String,
    #[serde(default)]
    pub highlight: bool,          // HL
    #[serde(default)]
    pub footnote: Option<u32>,    // FootnoteRef(1..)
}
```

**장점**
- SSOT 유지 — 표시 모델이 한 곳에서 정의된다.
- `InlineSpan → SpanData → Slint SpanData` 변환이 1:1 로 유지되어 누락 지점이 사라진다.
- 표 셀(`CellData.spans`)과 본문이 자동으로 같은 규칙을 탄다.
- Sprint 5 로드맵 원안("`SpanData` 에 각주/하이라이트 필드 추가")과 일치한다.

**단점 / 리스크**
- 코어 공개 계약 변경 → 생성 지점 전수 갱신 필요: [`ui_renderer.rs:234`](pgml_editor/src/ui_renderer.rs:234), [`editor_adapter.rs:62`](pgml_editor/src/editor_adapter.rs:62), [`editor_adapter.rs:91`](pgml_editor/src/editor_adapter.rs:91), 테스트 헬퍼.
- serde 하위호환(`#[serde(default)]`) 및 [`API.md`](docs/API.md) 동기화 필요.

**영향 파일:** [`pgml/src/span.rs`](pgml/src/span.rs), [`pgml_editor/src/ui_renderer.rs`](pgml_editor/src/ui_renderer.rs), [`pgml_editor/src/editor_adapter.rs`](pgml_editor/src/editor_adapter.rs), [`pgml_editor/ui/types.slint`](pgml_editor/ui/types.slint), [`pgml_editor/ui/editor.slint`](pgml_editor/ui/editor.slint), [`docs/API.md`](docs/API.md)

### B안 — 편집기 전용 래퍼(`UiSpan`)

코어 계약은 동결하고, `pgml_editor` 가 `ProcessedLine` 안에 표시 전용 구조체를 따로 둔다.

```rust
// pgml_editor/src/process_line.rs (B안 계약 초안)
pub struct UiSpan {
    pub base: pgml::span::SpanData, // 코어 계약(동결)
    pub highlight: bool,
    pub footnote: Option<u32>,
}
```

**장점**
- 코어 크레이트 무변경 — `pgml` 라이브러리 외부 소비자 영향 0.
- Sprint 5 변경이 편집기 크레이트로 국한된다.

**단점 / 리스크**
- `InlineSpan → SpanData → UiSpan` **3단 변환** — 필드 추가마다 3곳 수정.
- 실사용 표시 모델이 `SpanData` 에서 `UiSpan` 으로 이동 → **SSOT 이원화**.
- 표 셀 경로([`CellData`](pgml/src/span.rs:19))를 별도로 다시 뚫어야 해 중복 위험.
- [`types.slint`](pgml_editor/ui/types.slint:4) 의 `SpanData` 이름과 코어 `SpanData` 가 혼동된다.

**영향 파일:** [`pgml_editor/src/process_line.rs`](pgml_editor/src/process_line.rs), [`pgml_editor/src/ui_renderer.rs`](pgml_editor/src/ui_renderer.rs), [`pgml_editor/src/editor_adapter.rs`](pgml_editor/src/editor_adapter.rs), [`pgml_editor/ui/types.slint`](pgml_editor/ui/types.slint)

> **판정 기준:** 표시 모델의 단일 소유자가 코어인가 편집기인가. D2=A(행별 레이아웃 유지)를 택하면 표 셀까지 같은 규칙을 적용해야 하므로 A안이 유리하다.

---

## D2 — 미리보기 줄바꿈 전략

**질문:** `PGMLRichLine` 이 `HorizontalLayout` 기반이라 긴 문단이 가로로 넘친다. 래핑 지점 계산을 어디서 담당하는가?

### A안 — Rust 사전 계산 래핑 + 행별 Layout (**권장**)

렌더러가 문자별 추정 폭으로 시각 행을 분할해 span 목록을 **행 배열**로 내려보내고, Slint 는 행마다 `HorizontalLayout` 을 배치한다.

```text
ProcessedLine {
    spans: [SpanData],          // 기존(논리 라인)
    wrapped_spans: [[SpanData]],// 신규(시각 행 배열)  ← A안
}
```

- 폭 추정 규칙(상수로 동결): 한글·CJK = 2, 그 외 = 1, 탭 = 4. 초기 예산은 `WRAP_CHARS_PER_ROW` 상수로 시작한다.
- 행 분할은 **span 경계와 문자 경계 양쪽**을 지원한다(긴 단일 span 도 잘라야 한다).
- 논리 라인 1개 = `ProcessedLine` 1개 불변은 유지한다(줄 번호/캐럿 매핑 보존).

**장점**
- 결정적이고 **단위 테스트 가능**(폰트·GPU 없이 검증).
- 스타일·하이라이트·각주 마커 렌더가 그대로 유지된다(D1 과 상충 없음).
- 표 셀 렌더와 동일 규칙을 공유할 수 있다.

**단점 / 리스크**
- 비례폰트 폭 추정 오차 → 여유 마진으로 흡수, 후속 실측(measure API)으로 정교화.
- 창 폭 변경 시 재계산 경로가 필요 → 초기에는 고정 예산, 후속 과제로 분리.

### B안 — 단일 `Text` + 네이티브 `wrap: word-wrap`

span 들을 하나의 `Text` 로 병합하고 Slint 래핑에 위임한다. 서식이 섞인 라인은 스타일을 병합(또는 plain) 처리한다.

**장점**
- Slint 네이티브 폭 계산으로 정확, 리사이즈 자동 대응.
- 구현 코드량 최소.

**단점 / 리스크**
- 혼합 서식 라인에서 **스타일 손실 = 기존 기능 회귀**.
- 하이라이트 배경·각주 상단첨자를 요소 단위로 그릴 수 없어 **D1 결과와 상충**.
- 표 셀 경로와 렌더 규칙이 갈라져 이중 구현이 생긴다.

> **판정 기준:** 서식 보존(회귀 없음)과 리사이즈 대응의 우선순위. 서식 보존이 우선이면 A안.

---

## 3. 확정 후 산출물

| 산출물 | 위치 | 성격 |
|------|------|------|
| 결정 기록(ADR-S5) | [`plans/sprint5_decision_record.md`](sprint5_decision_record.md) | Sprint 5 SSOT (시그니처·상수·불변식 동결) |
| Sprint 5 SDD | `Documents/SDD_Sprint5_Expression_Completeness.md` (로컬 전용 · 저장소 미수록) | 정책·계약·리스크·완료 기준 — 커밋본 계약은 결정 기록이 정본 |
| 작업 보드 | [`kanban.md`](../kanban.md) | WIP=1, 완료 시 vaporize |

**응답 형식:** 아래 한 줄을 그대로 회신하면 확정된다.

```text
Sprint5 D1=? D2=?
```

예: `Sprint5 D1=A D2=A`
