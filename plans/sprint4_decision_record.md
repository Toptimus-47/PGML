# Sprint 4 결정 기록 — 편집 경험 핵심 (ADR-S4)

> **문서 유형:** Sprint 결정 기록(Decision Record) + 구현 계약(SSOT)
>
> **출처:** [`plans/sprint4_decision_dashboard.html`](sprint4_decision_dashboard.html) — 사용자 선택 요약 `Sprint4 1A 2A 3A 4A 5A 6A 7A 8A 9A 10A 11A [전 항목 결정 완료]`
>
> **상위 문서:** [`plans/sprint_roadmap.md`](sprint_roadmap.md) Sprint 4 — 편집 경험 핵심
>
> **공통 검증 명령:** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets` (경고 0, 테스트 전체 통과)
>
> **WIP = 1:** S4-1 → S4-7 순차 진행, 완료분은 칸반에서 즉시 제거(Vaporization).
>
> **원칙:** 본 문서 §2의 계약이 이번 스프린트의 단일 진실 원천이다. Code 모드는 시그니처·상수·불변식을 그대로 구현하며, 변경이 필요하면 본 문서를 먼저 개정한다.

---

## 1. 확정 요약 (11/11 = A안)

| # | 결정 | 확정 | 한 줄 요약 |
|:--:|------|:--:|------|
| D1 | Undo 이력 표현 | **A** | `raw_lines` 전체 스냅샷 + 깊이 상한 |
| D2 | 이력 단위·병합 | **A** | 동일 라인 연속 편집 병합(500ms 창) |
| D3 | 이력 커버 범위 | **A** | `raw_lines` 변경 진입점 **6계열 전체** |
| D4 | Undo와 dirty | **A** | Undo/Redo 후 `is_dirty = true` 유지 |
| D5 | 디바운스 소유 계층 | **A** | Rust `slint::Timer`, `EditorHandlers` 소유 |
| D6 | 디바운스 임계값 | **A** | `150ms` |
| D7 | 네비게이션 캐시 | **A** | `raw_lines` 버전 카운터 + 렌더 결과 캐시 |
| D8 | 검색 대상 | **A** | `raw_lines` 원문 |
| D9 | 매치 강조 | **A** | 1차는 `set-selection-offsets` 선택 이동만 |
| D10 | 이탤릭 처리 | **A** | `to_unicode_italic()` 제거 + Slint `font-italic` 위임 |
| D11 | S3-5 편입 | **A** | **분리** — Sprint 4는 편집 경험에 집중 |

**기각된 대안(B)과 기각 사유**

| # | B안 | 기각 사유 |
|:--:|------|------|
| D1 | diff/역연산 | 편집 종류별 역연산 버그가 원문을 직접 훼손할 수 있음 |
| D2 | 호출 1회 = 1스텝 | 한 줄 타이핑이 수십 undo 스텝이 되어 사용 불가 |
| D3 | 라인 편집·Tab만 | 표 편집 되돌리기 불가 → 사용자 기대 불일치 |
| D4 | 저장 마커 비교 | 비교 로직 오류 시 미저장 변경 유실 방향으로 오탐 |
| D5 | Slint 측 타이머 | 상태가 Rust/UI로 분산되어 SSOT 훼손 |
| D6 | 250ms | 입력 반영 지연이 체감됨(로드맵 표기 150ms) |
| D7 | 문자열 비교/해시 | 대용량 문서에서 비교 자체가 비용 |
| D8 | 표시 텍스트(AST) | 원문 오프셋 역매핑 오류 시 엉뚱한 위치 치환 |
| D9 | SpanData 강조 필드 | pgml 타입 계약(SSOT) 개정 + 렌더러 3곳 동시 변경 |
| D10 | 현행 유지 | ADR-004 G7과 충돌, 복사 텍스트가 원문과 불일치 |
| D11 | 편입 | 자산·라이선스 검토가 편집 기능 검증과 혼재 |

---

## 2. 구현 계약 (SSOT 동결 목록)

### 2.1 D1·D2·D3·D4 — Undo/Redo

**소유:** [`EditorHandlers`](../pgml_editor/src/handlers/mod.rs:24) (기존 상태 5개에 추가)

```rust
/// 이력 깊이 상한. 초과 시 가장 오래된 스냅샷을 드롭한다.
pub(crate) const HISTORY_DEPTH: usize = 100;
/// 동일 라인 연속 편집 병합 창(ms).
pub(crate) const HISTORY_MERGE_WINDOW_MS: u64 = 500;

pub(crate) struct History {
    snapshots: Vec<Vec<String>>,   // 각 원소 = 편집 직전 raw_lines 스냅샷
    cursor: usize,                 // snapshots 내 현재 위치 (0..=len)
    last_line: Option<usize>,      // 직전 편집 라인 인덱스 (병합 판정용)
    last_at: Option<Instant>,      // 직전 push 시각 (병합 판정용)
}
```

**불변식(계약):**

1. `push_history(line: Option<usize>)` 는 **편집 직전** 상태를 스냅샷으로 적재한다.
2. **병합 규칙(D2):** `line == last_line` 이고 `last_at` 으로부터 `HISTORY_MERGE_WINDOW_MS` 이내이면 push 를 생략하고 `last_at` 만 갱신한다. `line` 인자가 `None`(표 편집·치환 등 비라인 단위)이면 병합하지 않는다.
3. **브랜치 절단:** 새 편집이 발생하면 `cursor` 이후 스냅샷은 폐기한다(redo 스택 소거).
4. **상한:** `snapshots.len() > HISTORY_DEPTH` 이면 `remove(0)` 후 `cursor` 를 1 감소시킨다.
5. `undo()` 는 `cursor == 0` 이면 no-op, 아니면 `cursor -= 1` 후 `current_snapshot()` 을 `raw_lines` 에 복원하고 `sync_document()` 를 호출한다.
6. `redo()` 는 대칭적으로 동작하며, **현재 상태를 먼저 순방향 스냅샷으로 보존**한다(단순 왕복 시 데이터 손실 방지).
7. `undo`/`redo` 직후 **`is_dirty = true`**(D4).
8. 복원은 `raw_lines` **전체 교체**이며 개별 라인 패치는 금지한다(부분 적용 불일치 방지).

**push 훅 대상 6계열(D3) — 누락 금지:**

| # | 진입점 | 파일 |
|:--:|------|------|
| 1 | `handle_line_edited` | [`handlers/edit.rs`](../pgml_editor/src/handlers/edit.rs:8) |
| 2 | `handle_insert_tab` | [`handlers/edit.rs`](../pgml_editor/src/handlers/edit.rs:68) |
| 3 | `split_line` / `merge_line` | [`handlers/edit.rs`](../pgml_editor/src/handlers/edit.rs) |
| 4 | `apply_tag` 계열(서식 적용) | [`handlers/mod.rs`](../pgml_editor/src/handlers/mod.rs) |
| 5 | 표 편집(셀/행/열 추가·삭제) | [`handlers/table.rs`](../pgml_editor/src/handlers/table.rs) |
| 6 | Find/Replace 치환(S4-6) | 신규 |

**제외:** `handle_line_navigation` 은 편집이 아니므로 push 대상이 아니다.

**키 배선:** [`editor.slint`](../pgml_editor/ui/editor.slint:891) 의 `root-focus` FocusScope(및 라인 `TextInput` key-pressed)에서 `Ctrl+Z` → `undo-requested`, `Ctrl+Shift+Z`(및 `Ctrl+Y`) → `redo-requested` 콜백 호출.

### 2.2 D5·D6 — 디바운싱

```rust
/// 입력 정지 임계(ms).
pub(crate) const DEBOUNCE_MS: u64 = 150;
```

- `EditorHandlers` 가 `slint::Timer` 와 `pending_refresh: Cell<bool>` 을 소유한다.
- **`request_refresh()`** 가 단일 진입점: 타이머를 `TimerMode::SingleShot`(`DEBOUNCE_MS`)으로 (재)시작하고 `pending_refresh = true`.
- 콜백에서 `pending_refresh` 를 내리고 `refresh_model()` 을 실행한다.
- **동기 경로 유지 대상:** 파일 열기/새 문서/저장 직후 등 "즉시 정합이 필요한 경로"는 `refresh_model()` 직접 호출을 유지해도 된다. 편집 콜백(키 입력)에서만 `request_refresh()` 로 교체한다.
- **무손실 불변식:** 파싱 오류 토스트(Sprint 1 T8)는 디바운스로 억제되지 않아야 한다 — 최종 상태 기준 1회 표시 + 기존 중복 억제(`last_parse_error`) 유지.

### 2.3 D7 — 네비게이션 캐시

```rust
/// raw_lines 변경 세대. 모든 변경점에서 1 증가한다.
pub(crate) struct RenderCache {
    version: u64,
    rendered: Vec<crate::ui_renderer::RenderedLine>, // render_with_raw_lines 결과
}
```

- `raw_lines` 를 변경하는 **모든 경로**(6계열 + 파일 열기/새 문서 + Undo/Redo 복원)에서 `bump_version()` 을 호출한다. 누락은 stale 캐시로 이어지므로 회귀 테스트로 고정한다.
- `handle_line_navigation()` 은 `cache.version == raw_version` 이면 `parse_pgml` 과 `render_with_raw_lines` 를 **생략**하고 캐시를 사용한다.
- 캐시 미스 시에만 파싱·렌더 후 캐시를 갱신한다.
- **표 등 편집 모드 진입 판정 로직은 불변** — 캐시는 입력 소스만 바꾸며 `is_table_content`/`is_special`/`is_table_start` 의미를 바꾸지 않는다.

### 2.4 D8·D9 — Find/Replace

- **검색 대상:** `raw_lines`(원문). 라인 단위 순회, 매치 = `(line_idx: usize, byte_start: usize, byte_end: usize)`.
- **API 계약(핸들러):**
  ```rust
  pub(crate) fn find_next(&self, query: &str, from: Option<(usize, usize)>) -> Option<(usize, usize, usize)>;
  pub(crate) fn replace_current(&self, query: &str, replacement: &str) -> bool;   // push_history(None)
  pub(crate) fn replace_all(&self, query: &str, replacement: &str) -> usize;      // push_history(None) 1회
  ```
- **UTF-8 안전:** `byte_start` 는 `is_char_boundary` 검증을 통과해야 하며, 치환은 `split_at` 기반으로 수행한다(바이트 중간 절단 금지).
- **강조(D9):** 첫 매치에 대해 `set-current-line(line+1)` + `set-selection-offsets(start, end)` 만 수행한다. 렌더 타입(`SpanData`, `types.slint`) 변경은 **금지**한다(후속 과제로 명시).
- **이력 연동(D3-6):** `replace_current`/`replace_all` 은 치환 **직전** `push_history(None)` 을 호출한다.
- **UI:** 검색 바(질의 입력 + 다음/바꾸기/모두 바꾸기)를 [`editor.slint`](../pgml_editor/ui/editor.slint) 에 추가하고 `Ctrl+F` 로 포커스한다. 검색 바는 `Esc` 로 닫힌다.

### 2.5 D10 — 이탤릭 정합

- [`editor_adapter.rs`](../pgml_editor/src/editor_adapter.rs:60) 의 호출 2곳과 [`to_unicode_italic()`](../pgml_editor/src/editor_adapter.rs:153) 함수를 **삭제**한다.
- `display_text` 는 항상 `span.text.clone()` — **원문 무변형**.
- 시각 이탤릭은 Slint `font-italic` 속성에 위임한다. CJK는 기울지 않는다(ADR-004 G7 확정 사항, [`docs/LANGUAGE_SPEC.md`](../docs/LANGUAGE_SPEC.md) §2.2 정합).
- **회귀 테스트:** `document_to_line_model()` 출력의 모든 `SpanData.text` 연결이 입력 원문과 동일함을 검증(이탤릭 포함 문서 픽스처).

### 2.6 D11 — 범위 분리

- Sprint 4 에서 S3-5(내장 압축 CJK 폰트 + 라이선스 고지)는 **착수하지 않는다.**
- 해당 잔여는 칸반의 `pgml-pdf-004` 항목으로 유지하며 별도 스프린트로 기획한다.
- Sprint 3 SDD의 해당 Exit Condition은 **미충족 상태로 명시 유지**한다(완료 선언 금지).

---

## 3. 작업 순서·의존성

```mermaid
flowchart TD
    A[S4-1 결정 기록 및 정책 SDD] --> B[S4-2 이탤릭 치환 제거]
    A --> C[S4-3 디바운싱]
    C --> D[S4-4 네비게이션 캐시]
    D --> E[S4-5 Undo Redo 이력]
    E --> F[S4-6 Find Replace]
    F --> G[S4-7 회귀 테스트 및 검증]
```

- **B(S4-2) 독립·최저 비용:** 데이터 무결성 결함이므로 먼저 제거해 이후 테스트 기준선을 원문 정합 상태로 만든다.
- **C→D:** 디바운스가 `refresh_model` 단일 진입점을 정리한 뒤에야 캐시 무효화 지점(`bump_version`)을 한 곳에서 통제할 수 있다.
- **D→E:** Undo 복원도 `raw_lines` 변경점이므로 버전 카운터·캐시 계약이 먼저 확정되어야 복원 후 stale 캐시를 막을 수 있다.
- **E→F:** 치환이 이력 push 훅을 공유하므로 이력 계약 확정 후 착수한다.

## 4. 완료 기준 (Sprint 종합)

1. Ctrl+Z / Ctrl+Shift+Z 로 6계열 편집이 복원되며, 한 줄 타이핑은 1회 복원으로 되돌아간다.
2. 연속 입력 시 재파싱이 150ms 정지 후 1회로 수렴한다(디바운스 검증 테스트).
3. 방향키 이동이 재파싱 없이 동작한다(캐시 히트 검증).
4. `Ctrl+F` 로 검색 바가 열리고, 다음 찾기·바꾸기·모두 바꾸기가 `raw_lines` 기준으로 동작하며 치환이 Undo 로 복원된다.
5. 이탤릭 표시 텍스트가 원문과 바이트 단위로 일치한다.
6. `cargo build/test/clippy --workspace --all-targets` 전구간 통과, 경고 0.

## 5. 리스크

| # | 리스크 | 완화 |
|:--:|------|------|
| R1 | `bump_version()` 누락으로 stale 캐시 사용 | 6계열 + 파일 열기/새 문서/Undo 복원 전 지점을 회귀 테스트로 고정 |
| R2 | 스냅샷 메모리 증가 | `HISTORY_DEPTH = 100` 상한 + 대용량 문서(1만 라인) 수동 검증 |
| R3 | Undo 후 표 편집 상태(포커스/셀 인덱스) 불일치 | 복원 시 표 편집 모드 종료 후 `sync_document()` (표 인덱스 재계산 위임) |
| R4 | 디바운스로 인한 오류 토스트 지연/중복 | 최종 상태 기준 1회 표시 + `last_parse_error` 억제 유지 |
| R5 | 검색 오프셋과 UTF-8 경계 불일치 | `is_char_boundary` 검증 + 멀티바이트 픽스처 테스트 |
| R6 | Slint `Ctrl+Z` 가 `TextInput` 자체 undo 와 충돌 | FocusScope 에서 `accept` 로 소비하고 앱 이력만 사용(TextInput 기본 undo 비활성 확인) |
| R7 | U1(Slint 선택 읽기 API) 미확인 | D9=A 로 읽기 API 의존 회피 — 설정 API만 사용 |
