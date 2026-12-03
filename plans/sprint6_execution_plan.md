# Sprint 6 실행 계획 — 문법 확장 + 불변식 고정

> **문서 유형:** 실행 계획(구현 착수용) — 계약(SSOT)은 [`plans/sprint6_decision_record.md`](sprint6_decision_record.md), 경계는 [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md)
>
> **전제:** 확정 코드 `Sprint6 D1=A D2=A D3=A D4=A D5=A D6=A D7=B D8=B D9=A D10=A` — 재론 없음. 본 문서는 계약을 **구현 단위로 번역**할 뿐 계약을 변경하지 않는다.
>
> **범위:** `S6-1` → `S6-2` → `S6-3` → `S6-4` (WIP=1). 직렬화기·XDG·자동저장·최근문서·i18n·Slint 스모크는 **비포함**(S7/S8).
>
> **공통 게이트:** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets` (경고 0, 테스트 전체 통과)

---

## 1. 실측 현황 — 계약 대비 격차

| # | 지점 | 현재 코드(실측) | 계약이 요구하는 상태 | 격차 |
|:--:|---|---|---|:--:|
| 1 | [`Token`](../pgml/src/lexer/mod.rs:29) | `UnorderedList` · `OrderedList` · `BlockQuote` 는 **단위 variant**. 깊이 정보 없음 | `{ indent: u8 }` 구조체 variant | 🔴 |
| 2 | 마커 감지 게이트 [`next_token()`](../pgml/src/lexer/mod.rs:156) | `is_line_start`(**엄격**) 로 판정. 선행 공백이 있으면 목록·인용 마커 자체를 인식하지 못함 | `at_line_start`(선행 공백 허용) + 깊이 산출 | 🔴 |
| 3 | 탭 들여쓰기 | `"   "`(공백 3+)만 특수 처리. `\t- 항목` 은 **일반 텍스트로 흘러감** | 탭 1개 = 1단계 정본 | 🔴 |
| 4 | [`parse_list()`](../pgml/src/parser/block.rs:223) · [`parse_blockquote()`](../pgml/src/parser/block.rs:245) | 비재귀. 자식 블록을 **생성하지 않음**(항상 `children=[Paragraph]`) | 깊이 비교 기반 재귀 | 🔴 |
| 5 | [`list_raw_line_count()`](../pgml_editor/src/ui/list.rs:10) | `items.len()` — 자식 점유 줄 수 미포함 | `Σ(1 + 자식 점유 줄 수)` | 🔴 |
| 6 | [`render_list_block()`](../pgml_editor/src/ui/list.rs:19) | **모든** Paragraph 자식을 한 줄로 평탄 병합(자식 폐기) | DFS 평탄화, 자식은 별도 `ProcessedLine` | 🔴 |
| 7 | [`render_quote_block()`](../pgml_editor/src/ui/quote.rs:24) | 이미 자식 재귀 렌더 구현됨 (선행 완료) | `depth` 전파만 추가 | 🟡 |
| 8 | [`ProcessedLine`](../pgml_editor/src/process_line.rs:12) | `indent_level` **없음** | `indent_level: u8` (기본 0) | 🔴 |
| 9 | [`LineData`](../pgml_editor/ui/editor.slint:6) | `indent-level` **없음** | `indent-level: int` (0 = 최상위 센티널) | 🔴 |
| 10 | [`processed_line_to_line_data()`](../pgml_editor/src/editor_adapter.rs:51) | `indent_level` 미전달 | 전파 5지점 중 3번 | 🔴 |
| 11 | [`render_with_raw_lines()`](../pgml_editor/src/ui_renderer.rs:43) | `block.span.start_line` + `count` 로 매핑, 부족분 pad / 초과분 **truncate** | 재귀 `count` 정확성 필수 | ⚠️ |
| 12 | [`docs/LANGUAGE_SPEC.md`](../docs/LANGUAGE_SPEC.md:41) §1.4·§1.5 | 병합 규칙만 존재. **중첩 규칙 0** | 깊이 표기·표식 인정 조건·중첩 판정·혼합 금지·깊이 상한 | 🔴 |
| 13 | [`docs/API.md`](../docs/API.md:1) | [`escape_html()`](../pgml/src/span.rs:30) 정책 문서 **없음** | 문자 단위 단일 패스·멱등 아님·호출 1회 | 🔴 |
| 14 | `pgml_editor/tests/fixtures/` | 실제 PGML 은 `sample_comprehensive.pgml` 1종. 나머지 3종은 XML mockup(`mock_parser` 전용) | 실제 문법 픽스처 2종 이상 추가 | 🔴 |

> **핵심 발견:** 2번(마커 게이트)이 "중첩 미지원"의 **진짜 원인**이다. 파서만 재귀화해도 들여쓴 마커가 토큰화되지 않으므로 아무 일도 일어나지 않는다. 따라서 `S6-2` 는 **lexer 선행**이 필수다.

---

## 2. 파이프라인 (변경 축)

```mermaid
flowchart LR
    A[raw PGML line] --> B[lexer leading_indent]
    B --> C[Token marker with indent]
    C --> D[parser recursive list_and_quote]
    D --> E[AST nested children]
    E --> F[render DFS with depth]
    F --> G[ProcessedLine indent_level]
    G --> H[LineData indent-level]
    H --> I[Slint offset = indent_level x 16px]
```

---

## 3. 설계 확정 사항 (계약 파생 — 구현 시 이 값으로 고정)

### 3.1 깊이 산출 규칙 (lexer)

- **정본:** 선행 탭 1개 = 1단계.
- **관용:** 공백 4개 = 1단계(`spaces / 4`).
- **혼용:** 탭이 **1개라도** 있으면 탭 개수만 사용(공백 무시) — "탭 우선".
- **상한:** `MAX_NEST_DEPTH = 8` 로 **클램프**(초과분 평탄화, 파싱 실패 없음).
- **산출 지점:** 라인 선두 화이트스페이스만 스캔(`input[line_start..]`). 이미 소비된 공백(공백 3+ 스킵 규칙) 상태와 무관하게 **라인 전체 기준**으로 계산해 일관성을 보장한다.

상수는 [`pgml/src/lexer/mod.rs`](../pgml/src/lexer/mod.rs:29) 에 `pub const` 로 두고 [`pgml/src/lib.rs`](../pgml/src/lib.rs:18) 에서 재사용 가능하게 노출한다(파서가 같은 값을 참조해야 SSOT 이원화가 없다).

### 3.2 마커 인정 조건 (lexer)

- 판정 게이트를 `is_line_start` → **`at_line_start`** 로 교체한다(선행 공백/탭 허용).
- 선행 화이트스페이스 **오프셋을 건너뛴 뒤** `- ` · `* ` · `#. ` · `# ` · `> ` 를 판정하고, 마커 길이 + 스킵 길이만큼 `position` 을 전진시킨다.
- `1~3` 공백 들여쓴 마커는 **깊이 0** 으로 인정한다(기존 태그류의 "선행 공백 허용" 원칙과 동일).
- **가로줄(`[HR]`/`[HZ]`/`[HRZ]`) 판정은 기존 `is_line_start` 게이트를 그대로 유지**한다 — 계약 범위 밖 동작 변경을 만들지 않는다.
- **회귀 불변식:** 들여쓰기 0 문서의 AST 는 바이트 단위로 동일해야 한다(계약 §2.1-4).

### 3.3 파서 재귀 규칙

| 관찰 | 처리 |
|---|---|
| 같은 마커 종류 + **같은** `indent` | 같은 목록의 다음 항목 (`continue`) |
| **더 깊은** `indent` (목록/인용, 종류 무관) | 현재 항목/인용의 **자식 블록**으로 재귀 |
| 같은 `indent` + **다른** 종류 | 현재 목록 종료 → 새 블록(기존 "혼합 시 새 목록" 동작 유지) |
| **얕은** `indent` | 현재 재귀 수준 종료, 상위 수준으로 제어 반환 |
| 빈 줄(`Newline`) | 중첩 종료(중첩은 연속 라인에서만 성립) — 명세에 명문화 |

**불변식(계약 §2.1 재확인):**
1. `items[i].children[0]` 은 항상 `Paragraph`.
2. 자식 블록은 `children[1..]` 에 등장 순서대로.
3. 평탄 문서(들여쓰기 0) AST 불변.
4. `peek()` 의 불변 차용과 `&mut self` 호출이 충돌하지 않도록 **`peek().cloned()` 기반 매칭**을 사용한다(`E0502` 회피).

### 3.4 렌더 깊이 정의

- `indent_level` = **그 라인을 생성한 블록의 트리 깊이**(root = 0).
- 목록 항목 본문 = 항목이 속한 목록의 깊이(`depth`). 마커가 들여쓰기를 대신하므로 `depth` 그대로.
- 목록 자식 블록 = `depth + 1`.
- 인용문 자식 = `depth + 1` (인용 자체는 라인을 만들지 않음).
- `clean_text` · `spans[].text` 는 **원문 그대로**(들여쓰기 주입 금지, ADR-004 G7).
- **자식 폐기 금지:** 현행 "모든 Paragraph 자식 병합" 로직은 **첫 Paragraph(본문)만** 사용하도록 축소한다. 이는 자식 텍스트 중복 출력을 막는 필수 조건이다.
- 빈 목록/인용은 `vec![empty_processed_line()]` 1줄(줄 수 유지).

### 3.5 Slint 표면

- `LineData` 에 `indent-level: int` 추가(0 = 최상위 센티널, optional int 부재 관례).
- `INDENT_STEP = 16px` 상수를 [`pgml_editor/ui/types.slint`](../pgml_editor/ui/types.slint:1) 에 `export const` 로 1회 정의.
- `PGMLListLine` / `PGMLBlockQuote` 에 `in property <int> indent-level: 0;` 추가, 내부 좌측 패딩 = `indent-level * INDENT_STEP`.
- 호출 지점 2곳([`editor.slint:815`](../pgml_editor/ui/editor.slint:815), [`editor.slint:810`](../pgml_editor/ui/editor.slint:810))에서 `line.indent-level` 전달.
- 현재 편집 라인(TextEdit) 경로는 **무변경**(원문 표시).

---

## 4. 태스크 상세

### `S6-1` 명세·계약 개정 (선행 필수 — SBD)

1. [`docs/LANGUAGE_SPEC.md`](../docs/LANGUAGE_SPEC.md:41) §1.4 인용문 / §1.5 목록 확장:
   - §1.5.1 깊이 표기(탭 1 = 1단계 정본, 공백 4 = 관용, 혼용 시 탭 우선)
   - §1.5.2 표식 인정 조건(선행 공백/탭 허용)
   - §1.5.3 중첩 판정(증가 = 자식, 감소 = 조상 복귀)
   - §1.5.4 혼합 금지(같은 깊이에서 종류가 바뀌면 새 블록)
   - §1.5.5 깊이 상한 `MAX_NEST_DEPTH = 8`(초과분 평탄화, 오류 아님)
   - §1.5.6 빈 줄 종료 규칙
   - §1.4 에도 동일한 깊이·상한 규칙 참조를 명시(중첩 인용)
2. [`plans/sprint6_decision_record.md`](sprint6_decision_record.md) 에 **구현 세부 부록**(§2.1-1~2 의 산출식, 3.1~3.4 의 확정값) 추가 — 계약 본문 변경 아님, 해석 고정.
3. `D4`/`D5`·`D8=B` 계약 선언은 본문 §2.4·§2.5 에 이미 존재 → **확인만**.
4. 칸반: `S6-1` `[In Progress]` → 완료 즉시 제거.

**게이트:** `cargo build --workspace`

### `S6-2` lexer 들여쓰기 + parser 재귀화

| 순서 | 변경 지점 | 내용 |
|:--:|---|---|
| 1 | [`Token`](../pgml/src/lexer/mod.rs:29) | `UnorderedList { indent: u8 }` · `OrderedList { indent: u8 }` · `BlockQuote { indent: u8 }` |
| 2 | [`next_token()`](../pgml/src/lexer/mod.rs:156) | `leading_indent()` 헬퍼 신설 + `at_line_start` 게이트 + 선행 ws 스킵 후 마커 판정. HR 판정 게이트는 유지 |
| 3 | 상수 | `pub const MAX_NEST_DEPTH: u8 = 8;` · `pub const INDENT_SPACES_PER_LEVEL: usize = 4;` |
| 4 | [`peek_starts_new_block()`](../pgml/src/parser/mod.rs:90) · [`inline.rs`](../pgml/src/parser/inline.rs:254) stop 조건 | 구조체 variant 패턴(`{ .. }`)으로 갱신 |
| 5 | [`parse_block()`](../pgml/src/parser/block.rs:37) dispatch | `peek().cloned()` 후 `indent` 전달 |
| 6 | [`parse_list()`](../pgml/src/parser/block.rs:223) / [`parse_blockquote()`](../pgml/src/parser/block.rs:245) | 시그니처에 `indent` 추가 + 자식 재귀 + `parse_nested_child()` 공용 헬퍼 |
| 7 | lexer 단위 테스트 | `Token::X` 비교를 구조체 패턴으로 갱신 + **신규**: 탭 깊이, 공백 4=1단계, 혼용 탭 우선, 깊이 8 클램프, 1~3 공백 마커 = 깊이 0 |

**신규 파서 단위 테스트(필수):**
- 중첩 비순서 목록 2단계 → `items[0].children[1]` 이 `List`
- 중첩 인용 → `children[1]` 이 `BlockQuote`
- 목록 안 인용 / 인용 안 목록(깊이 증가 조합)
- 종류 혼합(같은 깊이) → 형제 블록 2개
- 얕은 복귀(2→1→0) 후 최상위 목록 재개
- 깊이 9 → 8 로 클램프되어 파싱 성공
- **평탄 문서 AST 동일성**: `NodeId` 를 제외한 (kind, level, text) 다이제스트가 고정 상수와 일치

**게이트:** `cargo test --workspace`

### `S6-3` 렌더 DFS 평탄화 + `indent_level` 전파 (전파 5지점)

| # | 위치 | 변경 |
|:--:|---|---|
| 1 | [`process_line.rs`](../pgml_editor/src/process_line.rs:12) | `pub indent_level: u8` 추가(기본 0). `empty_processed_line()` 및 모든 생성자 갱신 |
| 2 | [`ui/list.rs`](../pgml_editor/src/ui/list.rs:10) | `list_raw_line_count()` 재귀화 + `render_list_block()` DFS(본문 1줄 → 자식 블록 순차) + 본문은 **첫 Paragraph 만** |
| 3 | [`ui/quote.rs`](../pgml_editor/src/ui/quote.rs:24) | `depth + 1` 전파, `indent_level` 보존(덮어쓰지 않음) |
| 4 | [`ui/mod.rs`](../pgml_editor/src/ui/mod.rs:19) | `render_block_with_raw(block, raw, count, depth: u8)` 로 시그니처 확장, 8개 렌더러에 `depth` 전달 |
| 5 | [`ui_renderer.rs`](../pgml_editor/src/ui_renderer.rs:119) | 최상위 호출 `depth = 0`, `count` 재귀값 사용 |
| 6 | [`editor_adapter.rs`](../pgml_editor/src/editor_adapter.rs:98) | `indent_level: info.map(|x| x.indent_level as i32).unwrap_or(0)` |
| 7 | [`editor.slint:6`](../pgml_editor/ui/editor.slint:6) | `indent-level: int` 필드 추가 + 호출 2곳 전달 + `PGMLListLine`/`PGMLBlockQuote` 패딩 |
| 8 | [`types.slint`](../pgml_editor/ui/types.slint:1) | `export const INDENT_STEP: length = 16px;` |

**주의:** [`wrap_rows_test.rs`](../pgml_editor/tests/wrap_rows_test.rs:1) 등 `ProcessedLine` 리터럴을 만드는 테스트도 필드 추가 대상이다(컴파일 게이트로 검출).

**게이트:** `cargo test --workspace` (Slint 빌드는 `build` 에 포함)

### `S6-4` 픽스처·회귀·문서

1. **실제 문법 픽스처 3종 신규**(`pgml_editor/tests/fixtures/`):
   - `sample_nested_list.pgml` — 2단계 비순서/순서 혼합
   - `sample_nested_quote.pgml` — 중첩 인용 + 인용 내 문단 2개
   - `sample_nested_mixed.pgml` — 목록 안 인용, 인용 안 목록, 깊이 복귀
   - XML mockup 3종(`sample_basic/complex/error`)은 **`mock_parser` 전용으로 유지**(F2)
2. **"평탄화 순서 = raw 줄 순서" 회귀 테스트** (`pgml_editor/tests/`, 신규 `nested_invariant_test.rs`):
   - `render_with_raw_lines(doc, raw).len() == raw.len()` (모든 신규 픽스처)
   - `processed[i].clean_text` 가 `raw[i]` 의 부분 문자열(마커 제거 허용) — 순서 어긋남 검출
   - `indent_level` 시퀀스가 기대값과 일치(예: `[0,1,1,0]`)
   - 중첩 도입 후에도 기존 `sample_comprehensive.pgml` 라인 수 불변
3. [`docs/API.md`](../docs/API.md:1) `escape_html` 정책 명문화(코드 무수정, F1):
   - 문자 단위 단일 패스, 대상 `&` `<` `>` `"` `'`
   - 코드/일반 텍스트 동일 규칙(예외 없음)
   - 이중 인코딩 회피 방식 **미채택**(원문 손실 위험)
   - 멱등이 아님 → 텍스트당 **1회** 호출, 보장 지점 [`html_renderer.rs`](../pgml_editor/src/html_renderer.rs:87)
4. 칸반에서 `S6-4` 제거 + 스프린트 마감 기록(테스트 수치·미검증 항목) 작성.

**게이트:** 전체 게이트(경고 0)

---

## 5. 검증 매트릭스

| 계약 | 검증 수단 |
|---|---|
| §2.1-1 자식0 = Paragraph | 파서 단위 테스트(중첩 픽스처 전수) |
| §2.1-2 등장 순서 보존 | 파서 단위 테스트(목록 안 인용 → 인용 안 목록) |
| §2.1-4 평탄 AST 불변 | 다이제스트 회귀 테스트 |
| §2.1-5 깊이 상한 | 깊이 9 입력 파싱 성공 + 깊이 8 클램프 |
| §2.2-1 raw 1:1 | `len()` 동일성 3픽스처 |
| §2.2-3 평탄화 순서 | 부분 문자열 순서 검사 |
| §2.2-4 텍스트 무변형 | `clean_text` 에 `\t`/공백 주입 없음 단언 |
| §2.2-5 자식 폐기 금지 | 중첩 픽스처에서 자식 라인 존재 + 부모 텍스트 미중복 |
| §2.2-6 빈 블록 1줄 | `- ` 후 즉시 종료 입력 |
| F1 escape 정책 | 문서 존재 + `html_renderer` 호출 1회 확인 |
| F2 픽스처 | 신규 3종 로드 성공, mockup 은 mock_parser 에서만 사용 |

---

## 6. 리스크 및 완화

| # | 리스크 | 완화 |
|:--:|---|---|
| 1 | lexer 게이트 변경(`at_line_start`)이 기존 리터럴 텍스트 동작을 바꿈 | 들여쓰기 0 문서 다이제스트 회귀 + HR 판정 게이트 무변경 |
| 2 | 재귀 `count` 오차로 [`render_with_raw_lines`](../pgml_editor/src/ui_renderer.rs:43) 의 **truncate/pad** 가 자식 라인을 잘라냄 | `len()` 동일성 회귀를 `S6-3` 완료 즉시(픽스처 전 단계에서) 실행 |
| 3 | `peek()` 차용과 `&mut self` 충돌(E0502) | `peek().cloned()` 매칭 규약 고정 |
| 4 | 첫 Paragraph 외 자식 병합으로 텍스트 중복 | 본문 = `children[0]` 한정, 자식은 별도 라인 |
| 5 | Slint 미전파로 시각 들여쓰기 누락 | 5지점 체크리스트 + 어댑터 단위 테스트 |
| 6 | `ProcessedLine` 필드 추가로 테스트 다수 컴파일 실패 | 필드 추가를 `S6-3` 1스텝 선두에 두고 즉시 빌드 |
| 7 | S6~S7 영어 UI 규칙 위반 지속 | 신규 사용자향 문자열 창작 금지 + `// i18n:S8` 마커 |

---

## 7. 확정 대기(구현 착수 전 1회 확인)

| # | 항목 | 기본 채택안 |
|:--:|---|---|
| Q1 | `1~3` 공백 들여쓴 마커를 깊이 0 으로 인정(기존엔 리터럴 텍스트) | **인정**(명세 §2.1-2 근거) |
| Q2 | 더 깊은 위치의 **다른 종류** 마커(예: 목록 안 `#. `) | 부모 항목의 **자식 List 블록**(혼합 금지 + 중첩 보존 동시 만족) |
| Q3 | 빈 줄이 중첩을 종료 | **종료**(연속 라인만 중첩) |
| Q4 | `INDENT_STEP = 16px` 위치 | [`types.slint`](../pgml_editor/ui/types.slint:1) `export const` |
| Q5 | `ProcessedLine` 기본값 | 명시적 리터럴 유지(별도 `Default` 도입은 범위 밖) |

---

## 8. 백로그 보존 규칙 (Board vs Ledger)

전역 규칙의 **Vaporization(완료 즉시 보드에서 삭제)** 은 **실행 보드에만** 적용한다. "프로젝트 백로그에 남긴다"는 요구는 **영속 원장 분리**로 충족한다 — 같은 파일에서 삭제와 보존을 동시에 하면 WIP=1 규칙과 컨텍스트 절감이 모두 무너지기 때문이다.

| 계층 | 파일 | 쓰기 규칙 | 완료 시 |
|---|---|---|---|
| 실행 보드 | [`kanban.md`](../kanban.md) | 착수 1건만 `[In Progress]` (WIP=1) | **행 삭제** |
| 영속 원장 | [`plans/project_backlog.md`](project_backlog.md) | 상태 전이 갱신·추가 | **삭제 금지**(이력 보존) |
| 계약 SSOT | [`plans/sprint6_decision_record.md`](sprint6_decision_record.md) | 개정 이력 | 삭제 금지 |

**운영 규칙**

1. 원장 행은 **계약 단위(`S6-1`~`S6-4`)** 로 유지하고, 실행 스텝 13건은 본 문서 §3~§4 링크로 대체한다(동일 내용 이중 기재 금지 = SSOT 이원화 방지).
2. `S6-*` 완료 시: 보드 행 삭제 + 원장 상태 `[Done]` + **게이트 결과 1줄**(실행 출력 기반 수치) 기록.
3. `S7`·`S8` 이관 항목과 `S4-8`(사용자 수행)은 원장에 `[Carried]` 로 상주시킨다.
4. 원장과 보드가 어긋나면 **원장이 정본**이다(보드는 활성 1건만 표현하는 파생 뷰).
