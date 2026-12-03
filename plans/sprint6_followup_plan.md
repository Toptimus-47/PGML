# Sprint 6 후속 보완 계획 — 중첩 문법 실사용 결함 (S6F)

> **문서 유형:** 실행 계획 + 결함 인벤토리 (구현 착수용)
>
> **결정 대시보드(시각 mockup 포함):** [`plans/sprint6_followup_dashboard.html`](sprint6_followup_dashboard.html) · 텍스트 사본 [`plans/sprint6_followup_dashboard.md`](sprint6_followup_dashboard.md) — D1~D6 선택 UI + F1~F4·F7·F9 before/after mockup + 하단 확정 코드 요약 바
>
> **상위 계약:** [`plans/sprint6_decision_record.md`](sprint6_decision_record.md) §2 (ADR-S6) · 경계: [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md) §3
>
> **전제:** `S6-1`~`S6-4` 는 종료 상태다([`plans/project_backlog.md`](project_backlog.md:17)). 본 문서는 **계약 위반 수정**이 아니라 **계약이 미정의한 실사용 지점의 보완**을 다룬다.
>
> **WIP = 1:** `S6F-0` → `S6F-1` → `S6F-2` → `S6F-3` → `S6F-4` → `S6F-5`(→ 조건부 `S6F-6`) 순차 진행, 완료분은 칸반에서 즉시 제거.
>
> **공통 게이트:** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings` (경고 0, 전체 통과)

---

## 0. 실측 방법과 정직 한계 (먼저 읽을 것)

| 항목 | 내용 |
|---|---|
| 수행 방식 | **코드 경로 정적 대조** — 렌더 파이프라인 6파일, Slint 표면 1파일, 편집 핸들러 1파일, 파서 1파일, 렉서 1파일을 라인 단위로 비교 |
| **프로브 수행** | `S6F-0` 실행 완료 — `.local_data/s6f_probe`(리포 무수정, gitignore 대상)에서 F1·F4·F7·F8·F11 실측. 출력은 §7 에 원문 보존 |
| 표기 규칙 | `확정` = 코드 경로 + 실행 출력으로 확정 · `추정` = 프로브로 확정 필요(현재 0건) |
| 수치 원칙 | 테스트 개수·통과 수치는 **추정하지 않는다**. `S6F-0` 의 실행 출력만 기록 |

> **왜 프로브를 별도 태스크로 두는가:** `F4`·`F11` 은 "고정 예산"·"줄 수 계산"이라는 파이프라인 수치 문제라서 정적 대조만으로는 화면 결과를 확정할 수 없다. 추측으로 코드를 고치면 S5 불변식(raw 1:1)을 깨뜨릴 위험이 있어, 측정 → 계약 → 수정 순서를 강제한다.

---

## 1. 결함 인벤토리 (F1 ~ F11)

| # | 분류 | 실측 지점 | 증상 | 판정 |
|:--:|---|---|---|:--:|
| F1 | 렌더 | [`quote.rs:41-46`](../pgml_editor/src/ui/quote.rs:41) → [`editor.slint:817-830`](../pgml_editor/ui/editor.slint:817) | 인용문이 **모든 자식 줄**에 `is_blockquote = true` 를 덮어쓴다. Slint 는 `is-blockquote` 를 `PGMLListLine` 보다 먼저 분기하므로 **인용 속 목록의 표식(•, n.)이 사라지고** 인용 스타일로 렌더된다 | **확정** |
| F2 | 렌더 | [`editor.slint:116-131`](../pgml_editor/ui/editor.slint:116) + [`heading.rs:53`](../pgml_editor/src/ui/heading.rs:53) · [`heading.rs:103`](../pgml_editor/src/ui/heading.rs:103) | `PGMLWrappedRichLine` 에 `indent-level` 속성이 없다. 중첩 문단·헤더는 `ProcessedLine.indent_level` 이 채워져도 **표시 경로에 전달 지점이 없어** 들여쓰기가 보이지 않는다 | **확정** |
| F3 | 렌더 | [`code.rs:18`](../pgml_editor/src/ui/code.rs:18) · [`table.rs:24`](../pgml_editor/src/ui/table.rs:24) · [`misc.rs:24`](../pgml_editor/src/ui/misc.rs:24) · [`misc.rs:55`](../pgml_editor/src/ui/misc.rs:55) | 세 렌더러가 `_depth` 를 **미사용**하고 `indent_level: 0` 을 하드코딩한다. 중첩 컨텍스트의 코드·표·수평선·각주는 들여쓰기 0 | **확정** |
| F4 | 렌더 | [`editor_adapter.rs:60`](../pgml_editor/src/editor_adapter.rs:60) · [`wrap.rs:28`](../pgml_editor/src/wrap.rs:28) | 래핑 예산이 `WRAP_CHARS_PER_ROW = 80` **고정**. `indent_level` 이 커져도 행 예산은 그대로여서 가용 폭(`parent.width - 18px - indent×16px`, [`editor.slint:174-176`](../pgml_editor/ui/editor.slint:174))을 초과한다 → 깊은 중첩에서 우측 오버플로/클리핑 | **확정**(§7: 80셀 텍스트가 깊이 0 = 1행 / 깊이 ≥1 = 예산 적용 시 2행인데 고정 예산은 1행 유지. px 오버플로 크기는 폰트 의존 → 미검증) |
| F5 | 파서 | [`block.rs:289-302`](../pgml/src/parser/block.rs:289) | `parse_nested_child` 가 인정하는 자식은 `UnorderedList`/`OrderedList`/`BlockQuote` **3종뿐**. 코드·표·헤더·각주는 더 깊은 들여쓰기에서도 자식이 되지 못하고 상위(형제)로 승격된다 | **확정** |
| F6 | 파서 | [`block.rs:245-247`](../pgml/src/parser/block.rs:245) · [`block.rs:271-273`](../pgml/src/parser/block.rs:271) | 깊이 점프(0 → 2)를 "더 깊음"으로만 판정해 **구조 깊이 1** 로 축소한다. 원문 탭 2개와 표시 깊이 1단계가 불일치(표시 전용 파생값이므로 계약 위반은 아님) | **확정** |
| F7 | 편집 | [`edit.rs:127-157`](../pgml_editor/src/handlers/edit.rs:127) | Enter(라인 분할)가 **선행 들여쓰기를 승계하지 않는다**. 중첩 항목에서 Enter 를 누르면 새 줄이 깊이 0 이 되어 중첩이 즉시 종료된다. 목록 마커 승계도 없다 | **확정** |
| F8 | 편집 | [`edit.rs:159-180`](../pgml_editor/src/handlers/edit.rs:159) | Backspace 병합이 앞 줄과 뒤 줄을 그대로 이어 붙여 **잔여 탭이 텍스트 중간으로 유입**된다(깊이 판정은 선행 화이트스페이스만 보므로 이후 깊이도 어긋난다) | **확정** |
| F9 | 편집 | [`editor.slint:699-703`](../pgml_editor/ui/editor.slint:699) · [`edit.rs:58-80`](../pgml_editor/src/handlers/edit.rs:58) | Tab 이 **캐럿 위치에 무조건** `\t` 를 삽입한다(선행 전용 규칙 없음). **Shift+Tab(outdent) 이 아예 없다** → 깊이 감소를 키보드로 표현할 수 없다 | **확정** |
| F10 | 탐색 | [`edit.rs:41-54`](../pgml_editor/src/handlers/edit.rs:41) + [`list.rs:64`](../pgml_editor/src/ui/list.rs:64) · [`quote.rs:44`](../pgml_editor/src/ui/quote.rs:44) | ↑/↓ 내비게이션이 `is_special` 라인을 건너뛴다. 목록·인용 줄은 전부 `is_special = true` 이므로 **중첩 라인에 키보드로 도달할 수 없다**(마우스 클릭만 가능) | **확정** |
| F11 | 줄 수 | [`code.rs:9-11`](../pgml_editor/src/ui/code.rs:9) + [`ui_renderer.rs:91-98`](../pgml_editor/src/ui_renderer.rs:91) | `code_raw_line_count` 가 **항상 1** 인데 실제 `[CD]` 블록은 N줄(픽스처: [`sample_comprehensive.pgml:30-34`](../pgml_editor/tests/fixtures/sample_comprehensive.pgml:30) = 5줄)을 점유한다. 잔여 N-1 줄이 "미배정 라인"으로 채워져 표시 높이·블록 경계가 어긋난다 | **확정**(§7: raw 9 / processed 9 이지만 `code_start` 1줄이 `code_content` 4줄을 보유하고, 코드 본문·닫기 태그 3줄은 `spans=0` → 프리뷰 높이 0) |

### 1.1 왜 S6 회귀 테스트가 이것들을 놓쳤는가

| 누락 사유 | 근거 |
|---|---|
| 회귀 테스트가 **텍스트 부분 문자열**과 **줄 수**만 검사한다 | [`nested_invariant_test.rs:47-66`](../pgml_editor/tests/nested_invariant_test.rs:47) — 표식 소실(F1)·들여쓰기 미표시(F2/F3)는 검출 대상이 아님 |
| `indent_level` 시퀀스 검사가 **목록 줄만** 필터링한다 | [`nested_invariant_test.rs:73-77`](../pgml_editor/tests/nested_invariant_test.rs:73) — 문단·표·코드의 깊이는 미검증 |
| Slint 표면은 자동 검증이 없다(`S8-5` 이월) | 결정 기록 §5 이관 목록 |
| 코드 블록 점유 줄 수(F11)는 `sample_comprehensive` 에서 **플래그 존재만** 확인 | [`integration_test.rs:38-51`](../pgml_editor/tests/integration_test.rs:38) |

---

## 2. 확정이 필요한 결정 (D1 ~ D6)

> **재론 금지 원칙:** 아래는 사용자 1회 확정으로 동결한다. 확정 전에는 코드를 건드리지 않는다(SBD).

| # | 결정 사항 | 선택지 | 권장 | 근거 |
|:--:|---|---|:--:|---|
| **D1** | `F5` 중첩 허용 범위 | **(A)** 목록·인용만 자식으로 인정한다고 **명세에 명문화**(코드 무변경) · **(B)** 코드·표·헤더·각주까지 자식 허용(파서 확장) · **(C)** A + 표만 예외 허용 | **A** | ADR-S6 §2.1 은 "중첩 = 목록/인용 재귀"만 계약했다. B/C 는 AST·렌더·직렬화(S7)까지 파급되는 신규 계약이라 후속 스프린트로 분리하는 편이 SSOT 를 지킨다 |
| **D2** | `F2`/`F3` Slint 표면 방식 | **(A)** `PGMLWrappedRichLine` 에 `indent-level` 속성 추가 + 호출부 3곳 전달, 코드·표·HR·각주 컴포넌트에 동일 속성 추가 · **(B)** 공통 컨테이너 래퍼 컴포넌트 신설 | **A** | A는 `PGMLListLine`/`PGMLBlockQuote` 가 이미 쓰는 관례(`indent-level × Theme.indent-step`)를 그대로 확장한다. B는 Slint 레이아웃 재구성이라 회귀면적이 크다 |
| **D3** | `F4` 래핑 예산 | **(A)** `indent_level` 을 반영해 가용 예산을 `WRAP_CHARS_PER_ROW - indent × 2` 로 축소(셀 단위 근사) · **(B)** Slint 측 가변 폭 wrap 으로 전환 | **A** | ADR-S5 `D2=A`(Rust 사전 계산) 를 유지한다. B는 S5 계약 폐기 |
| **D4** | `F7`~`F9` 편집 동작 | **(A)** 최소 세트: Enter 시 선행 ws 승계, Tab 은 **선행 화이트스페이스 위치에서만** 깊이 변경, Shift+Tab outdent, Backspace 는 들여쓰기 1단계 제거를 우선 · **(B)** A + 목록 마커 자동 승계/제거(빈 항목 Enter 시 마커 삭제) | **B** | B는 마커 없이도 중첩 편집이 가능해 실제 사용 흐름을 닫는다. 다만 undo 1스텝 규약 검증 비용이 늘어난다 |
| **D5** | `F10` 키보드 탐색 | **(A)** `is_special` 중 **목록·인용만** 내비게이션 대상에 포함(예외 규칙 도입) · **(B)** 현행 유지(마우스 전용) | **A** | 중첩 문법의 실사용 진입점이 키보드인데 도달 자체가 불가한 것은 결함으로 본다. 표/코드는 계속 제외 |
| **D6** | `F6` 깊이 점프 표시 | **(A)** 표시 깊이를 lexer `indent` 기반으로 보정 · **(B)** 구조 깊이 유지 + **명세에 "점프는 1단계로 정규화"** 명문화 | **B** | ADR-S6 §2.1 "AST 에 깊이 필드 없음"(SSOT 이원화 방지)을 유지한다. A는 AST/ProcessedLine 에 새 깊이 채널을 만든다 |

**✅ 확정 코드(접수 완료):** `S6F D1=A D2=A D3=A D4=B D5=A D6=B`

**D1 부기(사용자 지시):** **A안으로 구현**하고 **B안 설계는 폐기하지 않고 문서로 보존**한다 — 착수 조건·파급 분석은 §9 부록에 고정했다. 따라서 `S6F-6` 은 **착수하지 않으며**, 원장에 `[Carried]`(설계 보존)로 상주시킨다.

**회신 경로:** [`plans/sprint6_followup_dashboard.html`](sprint6_followup_dashboard.html) 하단 요약 바(초기 선택값 = 위 확정 조합). 이후 D 변경이 필요하면 이 절과 대시보드 요약 바를 함께 갱신한다.

---

## 3. 변경 축 (파이프라인 관점)

```mermaid
flowchart TD
    A[S6F-0 실측 프로브] --> B[S6F-1 계약 명세 개정]
    B --> C[S6F-2 렌더 표면 F1 F2 F3]
    C --> D[S6F-3 래핑 예산 F4 F11]
    D --> E[S6F-4 편집 동작 F7 F8 F9 F10]
    E --> F[S6F-5 회귀 픽스처 마감]
    F --> G{Conditional D1=B}
    G -->|yes| H[S6F-6 파서 중첩 확장 F5]
    G -->|no| I[명세 명문화만]
```

---

## 4. 태스크 상세

### `S6F-0` 실측 프로브 (코드 무수정)

1. `/tmp` 전용 프로브 바이너리(`pgml_probe`)로 아래를 **재현 또는 반증**하고 출력 수치를 계획서 §7 에 기록한다.
   - `F4`: 중첩 깊이 0~4 각각에서 `wrap_spans` 행 수와 `indent_level × 16px` 초과 여부
   - `F11`: `[CD]` 5줄 입력에서 `render_with_raw_lines(...).len()` 대비 `code_content` 줄 수, 그리고 잔여 4줄의 `clean_text`/`spans` 상태
   - `F1`: 인용 속 목록 픽스처에서 생성된 `ProcessedLine` 플래그 조합(`is_blockquote` + `is_unordered_list` 동시 true) 확인
   - `F7`: `handle_split_line` 등가 시뮬레이션 — 분할 후 새 줄 문자열의 선행 ws 유무
2. 프로브는 **리포지토리 무오염**(`/tmp`), 산출물은 수치만 계획서에 반영.
3. 칸반: `S6F-0` `[In Progress]` → 완료 즉시 제거.

**게이트:** 프로브 성공 실행(수치 기록 완료)

### `S6F-1` 계약·명세 개정 (선행 필수)

1. [`plans/sprint6_followup_decision_record.md`](sprint6_followup_decision_record.md) **신설** — §2 의 D1~D6 확정 코드, F1~F11 처리 방침, 불변식 재확인(ADR-S6 §2.1·§2.2 유지).
2. [`docs/LANGUAGE_SPEC.md`](../docs/LANGUAGE_SPEC.md:79) §1.5 개정:
   - §1.5.3 보강 — 깊이 점프는 1단계로 정규화(D6=B)
   - §1.5.4 보강 — **중첩 허용 블록 = 목록·인용 한정**(D1=A 시), 코드·표·헤더·각주는 상위 형제로 승격
   - §1.5.7 **신설** — 편집기 들여쓰기 규칙(Enter 선행 ws 승계 / Tab 선행 전용 / Shift+Tab outdent / Backspace 깊이 우선 / 빈 항목 처리) — D4 확정안 그대로
   - §1.5.8 **신설** — 표시 깊이 = `indent_level × 16px`, 텍스트 무변형(ADR-004 G7 재확인)
3. [`plans/sprint5_decision_record.md`](sprint5_decision_record.md) §2.2 에 **래핑 예산 가감 조항**(D3=A, `budget = 80 - indent × 2`, 하한 20) 부록 추가 — 계약 본문 변경 아님.
4. 칸반: `S6F-1` 착수 → 완료 제거.

**게이트:** `cargo build --workspace` (문서만 변경이므로 빌드 회귀 0 확인)

### `S6F-2` 렌더 표면 수정 (F1, F2, F3)

| 순서 | 위치 | 변경 |
|:--:|---|---|
| 1 | [`ui/quote.rs`](../pgml_editor/src/ui/quote.rs:41) | `is_blockquote` 덮어쓰기를 **인용 고유 줄에만** 적용. 목록/표/코드 자식 줄의 식별 플래그를 보존(F1). 필요 시 `quote_open` 여부를 별도 필드로 분리하는 안 검토 |
| 2 | [`editor.slint`](../pgml_editor/ui/editor.slint:817) | 분기 우선순위 재정의 — `is-unordered-list`/`is-ordered-list` 를 `is-blockquote` 보다 먼저 평가(F1) |
| 3 | [`editor.slint:116`](../pgml_editor/ui/editor.slint:116) | `PGMLWrappedRichLine` 에 `in property <int> indent-level: 0;` 추가 + `content-area` 좌측 오프셋 적용(F2) |
| 4 | [`editor.slint:793`](../pgml_editor/ui/editor.slint:793) · [`805`](../pgml_editor/ui/editor.slint:805) | 문단/헤더 호출부에 `indent-level: line.indent-level` 전달(F2) |
| 5 | [`editor.slint:32`](../pgml_editor/ui/editor.slint:32) · [`196`](../pgml_editor/ui/editor.slint:196) · 코드/표 경로 | `PGMLCodeBlock`·`PGMLHRule`·`PGMLTable` 래퍼에 `indent-level` 적용(F3) |
| 6 | [`ui/code.rs`](../pgml_editor/src/ui/code.rs:18) · [`ui/table.rs`](../pgml_editor/src/ui/table.rs:24) · [`ui/misc.rs`](../pgml_editor/src/ui/misc.rs:24) | `_depth` → `depth` 로 승격하고 `indent_level: depth` 채움(F3) |
| 7 | [`ui_renderer.rs`](../pgml_editor/src/ui_renderer.rs:155) | `empty_processed_line` 은 0 유지(센티널 규약) — 예외 근거 주석 1줄 |

**게이트:** `cargo test --workspace` (Slint 빌드 포함)

### `S6F-3` 래핑 예산 + 줄 수 정합 (F4, F11)

1. [`wrap.rs`](../pgml_editor/src/wrap.rs:28) — `wrap_budget_for(indent_level) -> usize` 신설: `WRAP_CHARS_PER_ROW.saturating_sub(indent as usize * 2).max(20)`.
2. [`editor_adapter.rs`](../pgml_editor/src/editor_adapter.rs:60) — `info.indent_level` 을 예산 계산에 전달.
3. 래핑 단위 테스트 신규 3건: 깊이 0/2/4 에서 행 수 단조 증가, 하한 20 유지, 문자 보존 불변식(ADR-S5 §2.2-1) 재확인.
4. `F11` 처리(프로브 결과 기반) — `code_raw_line_count` 를 `block.span` 점유 줄 수로 산정하고, `code_content` 는 첫 줄에만 싣도록 조정. **S5 raw 1:1 불변식 회귀 테스트를 먼저 추가한 뒤 수정**(선행 실패 확인 → 수정 → 통과).
5. 칸반: 완료 제거.

**게이트:** `cargo test --workspace`

### `S6F-4` 편집 동작 (F7, F8, F9, F10)

| 순서 | 위치 | 변경 |
|:--:|---|---|
| 1 | [`edit.rs:127`](../pgml_editor/src/handlers/edit.rs:127) `handle_split_line` | 분할 지점 앞 선행 화이트스페이스를 새 줄 접두부로 **승계**. D4=B 확정 시 목록 마커 승계 + 빈 항목 마커 제거 |
| 2 | [`edit.rs:58`](../pgml_editor/src/handlers/edit.rs:58) `handle_insert_tab` | 캐럿이 선행 ws 구간 안일 때만 `\t` 삽입, 그 외에는 삽입 거부(또는 공백 4개 삽입) — §1.5.7 규칙대로 |
| 3 | 신규 `handle_outdent` | Shift+Tab — 선행 `\t` 1개 또는 공백 4개 제거, 캐럿 좌표 보정 |
| 4 | [`editor.slint:699`](../pgml_editor/ui/editor.slint:699) | `Key.Tab && modifiers.shift` → `outdent` 콜백 배선 |
| 5 | [`edit.rs:159`](../pgml_editor/src/handlers/edit.rs:159) `handle_merge_line` | 병합 시 뒤 줄의 선행 ws 제거 후 이어 붙이고, 현재 줄이 선행 ws만 남으면 1단계 축소 우선(§1.5.7) |
| 6 | [`edit.rs:41-54`](../pgml_editor/src/handlers/edit.rs:41) | 내비게이션 스킵 조건에 **목록·인용 예외** 추가(F10, D5=A). 표/코드 스킵은 유지 |
| 7 | 단위 테스트 | `handle_*` 는 `EditorHandlers` 의존이 크므로 **순수 헬퍼로 분리**(`indent_ops.rs`)해 분할/병합/outdent 를 테스트 가능하게 만든다 |

**게이트:** `cargo test --workspace`

### `S6F-5` 회귀·픽스처·마감

1. 신규 픽스처 2종 — `sample_nested_quote_list.pgml`(인용 속 목록 표식 검증), `sample_nested_deep.pgml`(깊이 4 + 문단/헤더/표/코드 조합).
2. `nested_invariant_test.rs` 확장:
   - 인용 속 목록 줄이 `is_blockquote && (is_unordered_list || is_ordered_list)` 조합을 유지(F1 고정)
   - 문단·헤더의 `indent_level` 시퀀스 검사(F2 고정)
   - 표·코드·HR 의 `indent_level` 검사(F3 고정)
   - 깊이 4 라인에서 래핑 행 수 ≥ 깊이 0 행 수(F4 고정)
3. `indent_ops` 단위 테스트 8건(분할·병합·outdent·빈 항목).
4. 문서 동기화 — [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md), [`plans/project_backlog.md`](project_backlog.md) 원장 상태 전이, 칸반 마감 블록(게이트 수치 1줄).
5. **미검증 명시:** 실제 16px 시각 렌더는 사용자 수동 검증(`F4`/`S4-8` 승계) — 완료 선언 금지.

**게이트:** 전체 게이트(경고 0)

### `S6F-6` (조건부 — D1=B 또는 C 채택 시에만)

1. [`block.rs:289`](../pgml/src/parser/block.rs:289) `parse_nested_child` 를 확장해 `CodeBlockOpen`/`TableOpen`/`HeaderOpen`/`FootnoteOpen` + 깊이 전달을 처리.
2. `parse_block` dispatch 시그니처에 `indent` 전달 경로 확장 + 자식 블록 스팬 보정.
3. 회귀 5건: 목록 안 표, 인용 안 코드, 깊이 복귀, 평탄 AST 불변.
4. 선행 조건: `S6F-2`(F3 렌더 전파) 완료 후에만 착수 — 렌더가 깊이를 못 받으면 중첩해도 화면에 드러나지 않는다.

**게이트:** 전체 게이트

---

## 5. 검증 매트릭스

| 결함 | 회귀 수단 |
|:--:|---|
| F1 | 인용 속 목록 픽스처 — 플래그 조합 + Slint 분기 우선순위(코드 대조) |
| F2 | 문단·헤더 `indent_level` 시퀀스 단언 + Slint 호출부 3곳 `indent-level` 전달 확인 |
| F3 | 표·코드·HR·각주 `indent_level` 단언 + `_depth` 미사용 0건 grep |
| F4 | 깊이별 래핑 행 수 단조성 + 하한 20 + 문자 보존 |
| F5 | D1=A → 명세 조항 존재 검사 / D1=B → 파서 단위 5건 |
| F6 | 명세 §1.5.3 문구 검사 + 깊이 점프 픽스처에서 `indent_level == 1` 단언 |
| F7 | `indent_ops` 분할 테스트(선행 ws 승계, 마커 승계) |
| F8 | 병합 테스트(잔여 탭 미유입) |
| F9 | outdent 테스트 + Slint `Shift+Tab` 배선 grep |
| F10 | 내비게이션 스킵 판정 순수함수 테스트(목록·인용 통과, 표·코드 스킵) |
| F11 | `[CD]` N줄 입력에서 `render_with_raw_lines().len() == raw.len()` + 잔여 줄 플래그 단언 |

---

## 6. 리스크 및 완화

| # | 리스크 | 완화 |
|:--:|---|---|
| 1 | Slint 속성 추가가 컴파일 전면 실패로 번짐 | `PGMLWrappedRichLine` → 호출부 3곳 → 코드/표/HR 순으로 **1파일 단위 빌드** |
| 2 | `is_blockquote` 의미 변경이 기존 인용 렌더·S5 테스트 회귀 | 별도 필드(`is_quote_content`) 도입안을 1순위로 검토, 기존 필드 의미는 보존 |
| 3 | 래핑 예산 변경이 S5 래핑 단위 테스트 7건 회귀 | 깊이 0 예산은 종전과 동일(80) → 기존 테스트 무영향, 신규는 깊이>0 만 |
| 4 | 편집 동작 변경이 undo 1스텝 규약(S4-5) 위반 | 각 핸들러에서 `push_history` 호출 1회 유지, outdent 는 Tab 과 동일 취급 |
| 5 | 내비게이션 예외 도입으로 표 진입 흐름 회귀 | `is_table_*` 스킵 조건은 무변경, 목록·인용만 예외 |
| 6 | `F11` 수정이 raw 1:1 불변식 파괴 | 회귀 테스트 선작성(실패 확인) → 수정 → 통과 순서 강제 |
| 7 | S6F 진행 중 신규 사용자향 문자열 창작 | ADR-S6 §2.5-2 준수 — 토스트는 기존 한국어 재사용, 불가피 시 `// i18n:S8` 마커 |

---

## 7. 프로브 결과 기록란 (`S6F-0` 에서 채움)

**실행 명령:** `CARGO_TARGET_DIR=<repo>/target cargo run --offline` (크레이트 위치 `.local_data/s6f_probe`, 리포 소스 무수정)

| 결함 | 측정 항목 | 실측값 | 판정 |
|:--:|---|---|:--:|
| F1 | `is_blockquote && (list)` 동시 참 여부 | 인용 속 목록 2줄 모두 `bq=true, ul/ol=true`, `indent` 1·2 → Slint 분기상 `PGMLBlockQuote` 로 렌더 | **확정** |
| F4 | 고정 예산 vs 깊이 반영 예산의 행 수 | 80셀(한글 40자) 입력: `indent=0` → 고정 1행 / 반영 1행. `indent=1..4` → 고정 **1행 유지**, 반영 예산(78/76/74/72) → **2행**. 가용 폭(창 800px 기준) 782→766→750→734→718px | **확정**(예산 미반영) · px 오버플로는 폰트 의존 **미검증** |
| F11 | `len()` 동등성 + 코드 줄 분포 | `raw=9 / processed=9`(동등), `code_start` 1줄의 `code_content.lines()=4`, 나머지 3줄(코드 본문 2 + `[/CD]` 1)은 `spans=0`, `is_special=false` | **확정** |
| F7 | 분할 후 새 줄 내용 | `"\t- 항목".split_at(len)` → `second=""` (선행 ws·마커 미승계) | **확정** |
| F8 | 병합 결과 문자열 | `"본문" + "\t- 항목"` → `"본문\t- 항목"` (탭이 텍스트 중간 유입) | **확정** |

**원문 출력(요약):**

```text
[F1] raw=3 processed=3
[F1] i=1 bq=true ul=true ol=false olIdx=0 indent=1 text="인용 속 목록 항목"
[F1] i=2 bq=true ul=false ol=true olIdx=1 indent=2 text="인용 속 순서 항목"
[F1] is_blockquote AND list = 2 (>=1 이면 Slint 분기상 표식 소실)
[F4] indent=0 fixed80_rows=1 dyn_budget=80 dyn_rows=1 avail_px(w=800)=782
[F4] indent=1 fixed80_rows=1 dyn_budget=78 dyn_rows=2 avail_px(w=800)=766
[F4] indent=4 fixed80_rows=1 dyn_budget=72 dyn_rows=2 avail_px(w=800)=718
[F7] split_at(end) -> first="\t- 항목" second="" (second.len=0 → 선행 ws 미승계)
[F8] merge -> "본문\t- 항목" (탭이 텍스트 중간으로 유입)
[F11] raw=9 processed=9
[F11] i=2 code_start=true spans=0 code_lines=4 clean="" rawLine="[CD rust]"
[F11] i=3 code_start=false spans=0 code_lines=0 clean="fn a() {" rawLine="fn a() {"
[F11] i=6 code_start=false spans=0 code_lines=0 clean="[/CD]" rawLine="[/CD]"
[F11] summary: code_content_lines=4 / len_equal=true
```

---

## 8. 문서 배치에 대한 예외 근거

전역 규칙은 문서를 `/Documents` 에 두도록 하지만, 본 리포지토리는 **`docs/`(명세·API SSOT) + `plans/`(스프린트 결정 기록·계획)** 관례를 이미 확립했고 `S4-8`·ADR-S6·S5 계약이 모두 이 구조를 링크로 참조한다. 새 문서를 `/Documents` 에 두면 동일 주제의 SSOT 가 이원화되므로, **기존 관례를 유지**한다(`plans/` 에 신규 결정 기록, `docs/` 에 명세 개정).

---

## 9. 부록 — D1=B 설계 보존 (구현 보류 · 사용자 지시)

> **지위:** 확정은 **`D1=A`**(중첩 허용 = 목록·인용 한정 명문화)다. 본 부록은 B안 설계를 **폐기하지 않고 보존**하기 위한 기록이며, 착수 승인 전까지 코드·명세에 반영하지 않는다. 원장 대응 행: [`plans/project_backlog.md`](project_backlog.md) `S6F-B` `[Carried]`.

### 9.1 목표
목록·인용의 자식 자리에 **코드 블록·표·헤더·각주**까지 중첩 허용한다(현재는 상위 형제로 승격).

### 9.2 선행 차단 요인 (실측)
1. **토큰이 깊이를 나르지 않는다** — `{ indent }` 구조체 variant 는 `UnorderedList`/`OrderedList`/`BlockQuote` 3종에만 존재한다([`pgml/src/lexer/mod.rs:37-43`](../pgml/src/lexer/mod.rs:37)). `HeaderOpen`/`CodeBlockOpen`/`TableOpen`/`FootnoteOpen` 에는 깊이 정보가 없어 parser 가 "더 깊음"을 판정할 수 없다.
2. **파서는 원문에 접근하지 않는다** — 토큰 스트림만 소비하므로 `leading_indent()` 를 재계산할 수단이 없다([`pgml/src/parser/block.rs:289`](../pgml/src/parser/block.rs:289)).
3. 결론: D1=B 는 **lexer 토큰 계약 확장이 선행**되어야 성립한다. 파서만 고쳐서는 아무 일도 일어나지 않는다(S6-2 에서 확인된 것과 동일한 구조).

### 9.3 설계 초안

| 계층 | 변경 |
|---|---|
| lexer 토큰 | `Token::{HeaderOpen{level, indent}, CodeBlockOpen{lang, indent}, TableOpen{name, indent}, FootnoteOpen{label, indent}}` — 기존 비교부를 `{ .. }` 구조체 패턴으로 갱신 |
| lexer 게이트 | 태그류는 이미 `at_line_start`(선행 공백 허용) 판정이므로 `indent` 산출만 추가하면 된다 |
| parser | `parse_nested_child` match 4분기 확장 + `parse_header`/`parse_code_block`/`parse_table`/`parse_footnote` 에 `indent` 인자 추가(현재는 미보유) |
| AST | **신규 필드 없음** — 중첩 구조가 깊이를 표현한다(ADR-S6 §2.1 유지, SSOT 이원화 없음) |
| 렌더 | 추가 변경 없음 — `S6F-2`(F3 depth 전파) 완료가 전제. `block_raw_line_count` 는 자식 합산 구조라 그대로 동작하되 **F11(코드 점유 줄 수) 해소가 선행 조건** |
| 직렬화(S7-2) | 중첩 표·코드의 들여쓰기 보존 조항을 S7 계약에 **먼저** 반영해야 왕복 보존(`parse(serialize(doc))`)이 성립 |
| 명세 | §1.5.4 "중첩 허용 블록" 조항을 A안(목록·인용)에서 확장 개정 |

### 9.4 리스크

| # | 리스크 | 완화 |
|:--:|---|---|
| B1 | 들여쓴 `[/CD]` 로 인한 코드 블록 조기 종료 | 닫기 태그 판정도 `at_line_start` + 깊이 비교로 통일 |
| B2 | 들여쓴 표 태그가 L2-2 회귀(인라인 `[TL]` 오인) 유발 | `at_line_start` 유지 + 기존 L2 회귀 테스트 재사용 |
| B3 | raw 1:1 매핑 파괴(자식 count 오차) | `F11` 선해소 + `len()` 동일성 회귀를 착수 전 실행 |
| B4 | 왕복 보존 실패(직렬화기가 중첩 표기 미지원) | `S7-2` 계약 선행 반영 |

### 9.5 착수 조건 (모두 충족 시에만)

1. `S6F-2`(F1·F2·F3) 및 `S6F-3`(F4·F11) 완료
2. `F11` 해소 확인 — 코드 블록 점유 줄 수 = 실제 raw 줄 수
3. `S7-2` 계약에 중첩 직렬화 조항 반영
4. 사용자 착수 승인

### 9.6 테스트 계획 (착수 시)
목록 안 표 / 인용 안 코드 / 깊이 복귀 / 평탄 문서 AST 불변 / serializer 왕복 — 5건.
