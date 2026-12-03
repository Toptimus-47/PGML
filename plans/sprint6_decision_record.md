# Sprint 6 결정 기록 — 문법 확장 및 불변식 고정 (ADR-S6)

> **문서 유형:** Sprint 결정 기록(Decision Record) + 구현 계약(SSOT)
>
> **출처:** [`plans/sprint6_decision_dashboard.html`](sprint6_decision_dashboard.html) (Markdown 사본: [`plans/sprint6_decision_dashboard.md`](sprint6_decision_dashboard.md))
> — 사용자 확정 코드 **`Sprint6 D1=A D2=A D3=A D4=A D5=A D6=A D7=B D8=B D9=A D10=A`**
>
> **분할 계약:** [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md) — Sprint 6/7/8 경계·이관·의존 순서의 SSOT
>
> **상위 문서:** [`plans/sprint_roadmap.md`](sprint_roadmap.md:149) Sprint 6
>
> **공통 검증:** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets` (경고 0, 테스트 전체 통과)
>
> **WIP = 1:** `S6-1` → `S6-2` → `S6-3` → `S6-4` 순차 진행, 완료분은 칸반에서 즉시 제거(Vaporization).
>
> **원칙:** 본 문서 §2의 계약이 이번 스프린트의 단일 진실 원천(SSOT)이다. Code 모드는 시그니처·상수·불변식을 그대로 구현하며, 변경이 필요하면 본 문서를 먼저 개정한다.

---

## 1. 확정 요약

### 1.1 선택 항목 (D1 ~ D10)

| # | 결정 | 확정 | 한 줄 요약 | 이번 Sprint 6 처리 |
|:--:|------|:--:|------|:--:|
| D1 | Sprint 범위·순서 | **A (개정)** | ADR 선행 + **코어 한정** + Sprint 7·8 분할 | ✅ 적용 |
| D2 | 중첩 문법 | **A** | 탭 1개 = 1단계(정본), 공백 4개 = 읽기 관용 | ✅ 구현 |
| D3 | 중첩의 라인 매핑 | **A** | raw 1줄 = `ProcessedLine` 1개 + `indent_level` | ✅ 구현 |
| D4 | 직렬화기 배치 | **A** | `pgml` 코어 `serializer` + 표 규칙 승격 | ⏭ Sprint 7 (`S7-2`) |
| D5 | 포맷 정규화 강도 | **A** | 보수적(구조만, 표기 보존) | ⏭ Sprint 7 (`S7-3`) |
| D6 | 최근 문서 저장소 | **A** | `.local_data/recent.json` | ⏭ Sprint 8 (`S8-1`) |
| D7 | 설정 경로 | **B** | XDG 이전 + 마이그레이션 | ⏭ Sprint 7 (`S7-1`) |
| D8 | i18n 방식 | **B** | Rust `tr()` + 로케일 JSON | ⏭ Sprint 8 (`S8-3`, `S8-4`) |
| D9 | 자동 저장·복구 | **A** | 주기 스냅샷 + 시작 시 복구 프롬프트 | ⏭ Sprint 7 (`S7-4`) |
| D10 | Slint 자동화 테스트 | **A** | 최소 스모크 | ⏭ Sprint 8 (`S8-5`) |

### 1.2 D1 개정 (재론 금지)

원 A안 "전체 7항목 순차 + ADR-S6 선행"은 **ADR 선행 원칙만 유지**하고 범위를 절단한다.

| 항목 | 원 A안 | 개정 후 |
|---|---|---|
| 범위 | Sprint 6 단일에서 7개 작업군 | Sprint 6 = 코어 문법 4태스크, 잔여는 Sprint 7·8 |
| 근거 | — | `D8=B` 확정으로 i18n이 "문구 한국어화"가 아니라 **UI 배선 전량 변경 + XDG 의존**을 가진 구조 변경이 됨(대시보드 D8 카드가 B안 리스크로 "UI 배선 대량 수정 / 스프린트 규모 급증"을 명시) |
| 순서 원칙 | 구조 → 직렬화 → 주변 | **위험 격리 → I/O 계층 → UI 표면·언어** |

### 1.3 고정 A안 (재론 없음)

| # | 항목 | 확정 내용 |
|:--:|---|---|
| F1 | `escape_html` 정책 | 문자 단위 단일 인코딩(`&` → `&` 포함) 유지, 코드/일반 텍스트 동일 규칙. "기존 엔티티 보존(이중 인코딩 회피)" 방식은 원문 손실 위험으로 **미채택**. 코드 수정 없이 [`docs/API.md`](../docs/API.md) 명문화만 수행 |
| F2 | 실제 PGML 픽스처 | XML mockup(`sample_basic/complex/error.pgml`)은 `mock_parser` 전용 유지. 실제 문법 픽스처(중첩 목록·중첩 인용·혼합 조합) 신규 추가 |
| F3 | 메뉴·☰ 현행 유지 | 동작 중인 [`menu-clicked`/`show-menu`](../pgml_editor/ui/editor.slint) 및 파일 메뉴는 변경하지 않고 미배선 항목만 후속 스프린트에서 채움 |
| F4 | `S4-8` GUI 수동 검증 | Sprint 6~8 백로그에 포함하지 않음(검증 주체 = 사용자). 완료 선언은 사용자만 가능 |

---

## 2. 구현 계약 (SSOT 동결 목록)

### 2.1 D2 — 중첩 문법 (명세 + lexer + parser)

**명세 조항 신설** — [`docs/LANGUAGE_SPEC.md`](../docs/LANGUAGE_SPEC.md) §1.4(목록)·§1.5(인용문)에 아래를 추가한다.

1. **깊이 표기:** 선행 **탭 1개 = 1단계**가 정본이다(ADR-004 G2 와 일관). 선행 **공백 4개 = 1단계**로 읽는 것은 관용이며, 탭과 공백이 혼용되면 **탭을 우선**한다.
2. **표식 인정 조건:** 선행 공백/탭이 있는 `- ` · `#. ` · `> ` 도 블록 표식으로 인정한다(L2 단계에서 통일된 "논리적 줄 시작 = 선행 공백 허용" 원칙의 연장).
3. **중첩 판정:** 직전 형제 항목보다 깊이가 증가하면 그 항목의 **자식**이 된다. 깊이가 감소하면 해당 깊이의 조상으로 복귀한다.
4. **혼합 금지:** 한 목록 안에서 순서 목록(`#. `)과 비순서 목록(`- `)을 섞으면 **새 목록 블록**으로 분리한다(기존 동작 유지).
5. **깊이 상한:** `MAX_NEST_DEPTH = 8`. 초과분은 평탄화하여 같은 깊이로 처리하고 파싱을 실패시키지 않는다(방어적 상한).

**토큰 계약** — [`pgml/src/lexer/mod.rs`](../pgml/src/lexer/mod.rs:157)

```rust
// 선행 들여쓰기 깊이(0-based)를 표식 토큰에 실어 보낸다.
// Why: 자식/조상 판정을 parser 가 깊이 비교만으로 수행하게 하여 lexer 는 판정하지 않는다.
pub enum Token {
    UnorderedList { indent: u8 },
    OrderedList { indent: u8 },
    BlockQuote { indent: u8 },
    // … 기존 variant 유지
}
```

**AST 계약** — 신규 필드 **없음**. 깊이는 기존 [`ListItem.children`](../pgml/src/ast.rs:131) · [`BlockQuote.children`](../pgml/src/ast.rs:115) 의 **중첩 구조 자체**가 표현한다(SSOT 이원화 방지).

**parser 계약** — [`parse_list()`](../pgml/src/parser/block.rs:223) / [`parse_blockquote()`](../pgml/src/parser/block.rs:245) 를 재귀화한다.

불변식:
1. `parse_list(ordered=false)` 의 `items[i].children[0]` 은 항상 `Paragraph`(항목 본문)다.
2. 자식 블록(중첩 목록/인용)은 `children[1..]` 에 **등장 순서대로** 들어간다.
3. 깊이가 같거나 감소하면 현재 재귀 수준을 종료하고 상위 수준으로 제어를 돌려준다.
4. 기존 평탄 문서(들여쓰기 0)의 AST 는 **바이트 단위로 동일**해야 한다(회귀 0).

### 2.2 D3 — 라인 매핑 (렌더러 + Slint)

**불변식(계약)** — Sprint 5에서 동결된 ADR-S5 §2.2-6(raw 1줄 = `ProcessedLine` 1개)을 깨지 않는다.

1. **1:1 유지:** `ProcessedLine` 1개 = raw 1줄. 중첩 도입으로 이 개수를 줄이거나 병합하지 않는다.
2. **점유 줄 수 재귀 계산:** `list_raw_line_count(block) = Σ (1 + 자식 블록들의 점유 줄 수)`, `quote_raw_line_count` 도 동일 규칙. 현행 [`list_raw_line_count()`](../pgml_editor/src/ui/list.rs:10) 의 `items.len()` 기반 계산을 폐기한다.
3. **평탄화 순서 = raw 줄 순서:** 렌더는 블록 트리를 **깊이 우선(DFS)** 으로 순회하며 `ProcessedLine` 을 생성한다. 이 순서는 원문 줄 순서와 일치해야 한다.
4. **`indent_level` 은 파생값:** 표시 전용이다. `clean_text`·`spans[].text` 는 **원문 그대로**이며 들여쓰기를 텍스트에 주입하지 않는다(ADR-004 G7).
5. **자식 폐기 금지:** [`render_list_block()`](../pgml_editor/src/ui/list.rs:19) 의 "비-Paragraph 자식 무시" 동작을 제거한다. 자식 블록은 별도 `ProcessedLine` 으로 렌더된다.
6. **빈 블록:** 항목이 0개인 목록/인용은 `vec![empty_processed_line()]` 1줄을 반환해 줄 수를 유지한다.

**타입 전파 경로(누락 금지)**

| # | 위치 | 변경 |
|:--:|---|---|
| 1 | [`process_line.rs`](../pgml_editor/src/process_line.rs) `ProcessedLine` | `indent_level: u8` 필드 추가(기본 0) |
| 2 | [`ui/list.rs`](../pgml_editor/src/ui/list.rs:19) / [`ui/quote.rs`](../pgml_editor/src/ui/quote.rs:10) | 재귀 렌더 + `indent_level` 채움 |
| 3 | [`editor_adapter.rs`](../pgml_editor/src/editor_adapter.rs) | `ProcessedLine → LineData` 변환 시 `indent_level` 전달 |
| 4 | [`pgml_editor/ui/types.slint`](../pgml_editor/ui/types.slint:4) 또는 LineData 정의부 | `indent-level: int` 추가 |
| 5 | [`pgml_editor/ui/editor.slint`](../pgml_editor/ui/editor.slint) | 행 좌측 오프셋 = `indent-level × INDENT_STEP` (상수 `INDENT_STEP = 16px`) |

> **Slint 센티널 주의:** Slint 에는 optional int 가 없으므로 `indent-level` 은 **0 = 최상위**로 표현한다(ADR-S5 §2.1 의 `footnote` 센티널과 동일 관례).

### 2.3 F1 — `escape_html` 정책 명문화

[`docs/API.md`](../docs/API.md) 에 다음을 명시한다(코드 변경 없음):

1. `escape_html()` 은 **문자 단위 단일 패스** 인코딩이며 대상은 `&`, `<`, `>`, `"`, `'` 다.
2. 코드 블록 텍스트와 일반 텍스트에 **동일 규칙**을 적용한다(예외 없음).
3. 이미 존재하는 엔티티(`&` 등)를 보존하는 "이중 인코딩 회피" 방식은 **채택하지 않는다** — 원문 손실 위험이 있기 때문이다.
4. 따라서 `escape_html()` 은 **멱등이 아니다**. 호출 지점은 텍스트당 **1회**여야 하며, 이를 [`html_renderer.rs`](../pgml_editor/src/html_renderer.rs:87) 가 보장한다.

### 2.4 D4·D5 — 직렬화기 계약 골격 (Sprint 7 동결 예고)

Sprint 6 에서는 **구현하지 않지만 계약 방향을 미리 선언**해 S6 산출물이 S7과 어긋나지 않게 한다.

1. 배치: `pgml` 코어 `pgml::serializer` — 에디터 전용 구현 금지.
2. 표 규칙(G2 탭 정본, G3 셀 수, G4 별칭 보존)은 **코어 단일 구현**으로 승격하고, [`try_to_pgml_markup()`](../pgml_editor/src/table_editor.rs:157) 는 위임만 남긴다.
3. 불변식: **왕복 보존**(`parse(serialize(doc))` 의 구조·표기가 `doc` 과 일치) 및 **멱등성**(`serialize(parse(serialize(doc))) == serialize(doc)`).
4. 정규화 강도(`D5=A`): 구조만 정규화하고 **원문 표기(별칭·탭 구분자)는 보존**한다.

### 2.5 D8=B — i18n 계약 골격 (Sprint 8 동결 예고) + S6 준수 규칙

1. 방식: Rust `tr(key)` + 로케일 JSON(`assets/locales/{ko,en}.json`), Slint 는 `Strings` 구조체를 `in-out property` 로 주입받는다.
2. **S6 준수 규칙(즉시 적용):** Sprint 6 에서 **신규 사용자향 문자열을 창작하지 않는다**. 토스트·다이얼로그가 필요하면 기존 한국어 문구를 재사용한다. 불가피하면 `// i18n:S8` 마커를 부착해 S8 sweep 대상으로 강제 수집한다.
3. **이유(정직 기록):** `D8=B` 를 S8 로 미루는 대가로, Sprint 6~7 동안 사용자향 영어 UI(전역 규칙 위반)가 **지속**된다. 완화책은 위 2항과 S8-4 의 "잔존 영어 검사"다.

---

## 3. 태스크·순서·게이트

| 순서 | ID | Task | 게이트 |
|:--:|:--:|---|---|
| 1 | `S6-1` | ADR-S6 동결 + 명세 §1.4·§1.5 중첩 규칙 신설 + 본 문서 §2.4·§2.5 계약 선언 | `cargo build --workspace` |
| 2 | `S6-2` | lexer 들여쓰기 → 토큰 `indent` 전달, `parse_list`/`parse_blockquote` 재귀화 | `cargo test --workspace` |
| 3 | `S6-3` | 렌더 평탄화(DFS) + `ProcessedLine.indent_level` + Slint `indent-level` 전파 + 점유 줄 수 재귀 계산 | `cargo test --workspace` |
| 4 | `S6-4` | 실제 PGML 픽스처 확대 + "평탄화 순서 = raw 줄 순서" 회귀 + `docs/API.md` escape 정책 명문화 | 전체 게이트(경고 0) |

> `S6-1` 을 먼저 두는 이유: 명세 SSOT 개정 없이 파서를 먼저 고치면 SBD(명세 = 법) 위반이 된다.

---

## 4. 리스크 및 완화

| # | 리스크 | 완화 |
|:--:|---|---|
| R1 | 중첩이 raw 1:1 매핑을 깨 줄번호·캐럿 회귀 | §2.2 계약 + 평탄화 순서 회귀 테스트(`S6-4`) |
| R2 | 기존 평탄 문서 AST 변형 | 들여쓰기 0 문서의 AST 동일성 회귀 테스트 |
| R3 | 깊이 폭주로 인한 스택/성능 이슈 | `MAX_NEST_DEPTH = 8` 상한 + 초과분 평탄화 |
| R4 | Slint `indent-level` 미전달로 시각 들여쓰기 누락 | 전파 지점 5곳 체크리스트(§2.2) + 어댑터 단위 테스트 |
| R5 | S6~S7 기간 영어 UI 규칙 위반 지속 | §2.5-2 신규 문자열 금지 + `// i18n:S8` 마커 |

---

## 5. 이관 목록 (Sprint 6 비포함 — 명시적 승계)

| 이관 항목 | 목적지 | 계약 위치 |
|---|:--:|---|
| PGML 직렬화기/포맷터 (R13, D4·D5) | Sprint 7 `S7-2`·`S7-3` | 분할 계획 §4, 본 문서 §2.4 |
| XDG 설정 경로 (D7=B) | Sprint 7 `S7-1` | 분할 계획 §4 |
| 자동 저장·복구 (R28, D9) | Sprint 7 `S7-4` | 분할 계획 §4 |
| `settings-opened` 배선·메뉴 잔여 (R8 부분) | Sprint 7 `S7-5` | 분할 계획 §4 |
| 최근 문서·사이드바 패널 (R7, D6) | Sprint 8 `S8-1`·`S8-2` | 분할 계획 §5 |
| i18n 한국어화 (R26, D8=B) | Sprint 8 `S8-3`·`S8-4` | 분할 계획 §5, 본 문서 §2.5 |
| Slint 최소 스모크 (R25, D10) | Sprint 8 `S8-5` | 분할 계획 §5 |
| `S4-8` GUI 수동 검증 | 사용자 수행(승계 유지, F4) | — |

> Sprint 7·8 의 decision record 는 본 문서와 분할 계획에서 파생한다(분할 계획 §10-2, §10-3).

---

## 6. 구현 세부 확정 (해석 고정 — 계약 변경 아님)

> 계약 본문(§2)은 불변이며, 본 절은 **계약이 위임한 해석 지점**을 실행 계획 [`plans/sprint6_execution_plan.md`](sprint6_execution_plan.md) §3 과 1:1 로 고정한다. 충돌 시 §2 가 우선한다.

### 6.1 깊이 산출식 (`MAX_NEST_DEPTH` 클램프 포함)

| 항목 | 확정값 |
|---|---|
| 정본 | 선행 **탭 1개 = 1단계** |
| 관용 | 선행 **공백 4개 = 1단계** (`spaces / 4`) |
| 혼용 | 탭이 1개라도 있으면 **탭 개수만** 사용(공백 무시) |
| 상한 | `MAX_NEST_DEPTH = 8` 로 **클램프**. 초과분 평탄화, 파싱 실패 없음 |
| 산출 기준 | 라인 선두 화이트스페이스 구간(`input[line_start..]`) — 이미 소비된 공백 유무와 무관하게 라인 전체 기준 |

### 6.2 마커 게이트 확정

1. 목록·인용 마커 판정은 `at_line_start`(선행 공백 허용)로 수행하고, 선행 화이트스페이스를 **건너뛴 뒤** 마커를 판정한다.
2. 들여쓰기 **1~3 공백** 마커는 깊이 0(최상위)으로 처리한다.
3. **가로줄 판정 게이트는 기존 `is_line_start` 를 유지**한다 — 계약 범위 밖 동작 변경 금지.
4. 들여쓰기 0 문서의 AST 는 바이트 단위로 동일해야 한다(계약 §2.1-4).

### 6.3 파서 재귀 판정표

| 관찰 | 처리 |
|---|---|
| 같은 종류 + 같은 `indent` | 같은 목록의 다음 항목 |
| **더 깊은** `indent` (목록/인용, 종류 무관) | 현재 항목/인용의 **자식 블록**으로 재귀 |
| 같은 `indent` + **다른 종류** | 현재 목록 종료 → 새 블록(기존 "혼합 시 새 목록" 유지) |
| **얕은** `indent` | 현재 재귀 수준 종료, 상위로 제어 반환 |
| 빈 줄 | 중첩 종료(연속 라인에서만 성립) |

> `peek()` 의 불변 차용과 `&mut self` 호출 충돌(E0502)을 피하기 위해 **`peek().cloned()` 매칭**을 규약으로 고정한다.

### 6.4 `indent_level` 의미 확정

- `indent_level` = 그 라인을 생성한 **블록의 트리 깊이**(root = 0). 표시 전용 파생값이다.
- 목록 항목 본문 = 그 목록의 `depth`(마커가 들여쓰기를 대신함). 목록 자식 = `depth + 1`. 인용문 자식 = `depth + 1`.
- `clean_text` · `spans[].text` 는 **원문 그대로**(들여쓰기 주입 금지, ADR-004 G7).
- 목록 항목 렌더는 **첫 Paragraph(본문)만** 사용한다 — 종전 "모든 Paragraph 병합"은 자식 텍스트 중복을 만들므로 폐기한다.

### 6.5 Slint 표면 확정

- `LineData.indent-level: int`, **0 = 최상위** 센티널(optional int 부재 관례).
- `INDENT_STEP = 16px` 는 [`pgml_editor/ui/types.slint`](../pgml_editor/ui/types.slint) 에 `export const` 로 1회 정의.
- 좌측 오프셋 = `indent-level × INDENT_STEP` (목록 라인·인용 라인 컴포넌트에만 적용, 현재 편집 라인 경로 무변경).
