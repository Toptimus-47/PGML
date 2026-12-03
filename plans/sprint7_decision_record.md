# ADR-S7 — Sprint 7 문서·설정 I/O 계층 결정 기록 (SSOT)

> **문서 유형:** 스프린트 결정 기록 + 마일스톤/롤백 계약. 본 문서 §2 의 계약은 불변이며, 코드·테스트는 이 계약을 따른다.
>
> **상위 문서:** [`plans/sprint_roadmap.md`](sprint_roadmap.md:170) Sprint 7 · **분할 경계:** [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md:78) §4 · **S6 계약:** [`plans/sprint6_decision_record.md`](sprint6_decision_record.md) §2.4
>
> **확정 코드:** `Sprint7 D-S7-1=A D-S7-2=A D-S7-3=A` (사용자 승인 — 권고 기본값 3건 전량 채택, 2026-02 기준 본 문서 동결)
>
> **공통 게이트(모든 마일스톤):** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings` (경고 0 · 테스트 전체 통과)
>
> **WIP = 1** · 완료 태스크는 [`kanban.md`](../kanban.md) 에서 즉시 제거(Vaporization) · 상태 이력은 [`plans/project_backlog.md`](project_backlog.md) 원장이 정본

---

## 1. 확정 요약

| 결정 | 확정 | 내용 | 이 결정이 막는 것 |
|:--:|:--:|---|---|
| `D-S7-1` | **A** | **직렬화는 구조 왕복만 책임진다.** 표기 보존은 포맷터(라인 기반)가 책임지고, AST 에 표기 필드(`Table.alias` 등)를 추가하는 확장안은 범위 외 | AST 대수술로 인한 파서·렌더러 5경로·기존 225 테스트 회귀 |
| `D-S7-2` | **A** | 사용자 설정 = **XDG_CONFIG_HOME**, 캐시·자동 저장 = **XDG_CACHE_HOME**, `.local_data` = **리포 내 개발·테스트 전용** + `PGML_DATA_DIR` 오버라이드 | CWD 상대 설정으로 실행 디렉터리마다 값이 갈리는 문제 |
| `D-S7-3` | **A** | 신규 사용자향 문자열은 **복구 프롬프트·포맷 메뉴 항목만** 예외 허용하고 전부 `// i18n:S8` 마커 부착 | S6~S7 문자열 금지 규칙의 무단 확장 |
| `D-S7-4` | **A** | 포맷 정규화 집합 = 개행 정규화·후행 공백 제거·연속 빈 줄 축약·선두 빈 줄 제거. **코드 블록·표 블록 본문은 대상 제외** | 포맷 1회로 셀 소실·코드 공백 소실 |
| `D-S7-5` | **A** | 설계 문서는 `plans/`, 언어·API SSOT 는 `docs/`, `Documents/` 는 부재 상태 그대로 두고 만들지 않는다 | 존재하지 않는 경로 링크 반복 |

### 1.1 `D-S7-1` 이 계약을 바꾸는 이유(실측)

| 근거 | 현행 코드 | 함의 |
|---|---|---|
| [`ast.rs`](../pgml/src/ast.rs:119) | `Table { name, rows }` — 별칭(`TL`/`TB`/`TBL`)·제목 구분자·셀 구분자 표기 없음 | AST 만으로 §1.6.3 의 "원본 별칭 보존"을 만족할 수 없다 |
| [`ast.rs`](../pgml/src/ast.rs:121) | `HorizontalRule` 단일 variant | `[HR]`/`[HZ]`/`[HRZ]` 표기 구분 소실 |
| [`ast.rs`](../pgml/src/ast.rs:117) | `List { ordered }` | `-`/`*` 표기 구분 소실 |
| [`handlers/mod.rs`](../pgml_editor/src/handlers/mod.rs:66) | 실행 시점 정본은 `raw_lines: Vec<String>` | AST→PGML 역방향 경로가 존재하지 않는다(신규) |
| [`table_editor.rs`](../pgml_editor/src/table_editor.rs:45) | 별칭·구분자 보존이 **이미 뷰모델에 구현**되어 있다 | 표기 보존의 정본은 AST 가 아니라 원문 계층이다 |

→ 따라서 **직렬화기 = 정본 표기 생성기**, **포맷터 = 원문 보존 정규화기**로 역할을 분리한다.

---

## 2. 계약

### 2.1 직렬화 계약 (`S7-2`)

**배치:** `pgml` 코어. 모듈은 `pgml/src/serialize/` 아래 `mod.rs`(진입점) · `table.rs`(표 규칙) · `inline.rs`(인라인 방출) 로 분해한다. 에디터 전용 구현은 금지한다.

**공개 API 골격**

```rust
// pgml/src/serialize/mod.rs
pub fn serialize_document(doc: &Document) -> Result<String, SerializeError>;
pub fn serialize_block_lines(block: &Block, depth: usize) -> Result<Vec<String>, SerializeError>;

// pgml/src/serialize/table.rs — 표기 보존 경로(표 편집기 소비자)
pub struct TableNotation { pub tag: TableTag, pub title_delim: Option<char> }
pub enum TableTag { Tbl, Tl, Tb }
pub fn escape_cell(cell: &str) -> String;
pub fn serialize_table(
    notation: &TableNotation,
    title: &str,
    rows: &[Vec<String>],
) -> Result<Vec<String>, SerializeError>;
```

**정본 표기 규칙(방출 측)**

| 블록 | 정본 방출 | 근거 |
|---|---|---|
| Heading | `[H{1..6}] {text}` | 명세 §1.1 |
| Paragraph | 인라인 방출 후 단일 논리 라인 | §1.2 |
| CodeBlock | `[CD lang]` ~ `[/CD]`, 본문 **무이스케이프 원문** | §1.3 · G9 |
| BlockQuote | 각 줄 `> ` 접두, 깊이만큼 반복 | §1.4 |
| List | 비순서 `- `, 순서 `#. `, 깊이만큼 **탭 1개** | §1.5 · G2 |
| Table | `[TBL]` + **탭 조인** + `[/TBL]` (문서 단위 경로의 정본) | §1.6.1 · G2 |
| HorizontalRule | `[HR]` | §1.7 |
| Footnote | `[fn]` ~ `[/fn]` | §1.8 |

**인라인 방출 규칙**

1. 속성 열기 순서 고정: `[B]` → `[I]` → `[U]` → `[CL]` → `[HL]` → `[C=값]`.
2. 속성이 하나라도 있으면 텍스트 뒤에 `[/TC]` 1회로 전부 닫는다(속성별 닫기 미사용 — 방출 단순화·모호성 제거).
3. 리터럴 이스케이프: `` ` `` → `` `` ``, `[` → `` `[`` 를 **문자 단위**로 적용한다. 코드 블록 본문에는 적용하지 않는다(§2.8 · G10).
4. `SpanAttr::FootnoteRef` 는 본문에 마커만 남기므로 방출 시 무시하고, 각주 본문 블록이 `[fn]` 블록으로 방출된다.

**왕복 정의(핵심 — 해석 고정)**

- **구조 동등 `≡`:** 두 `Document` 를 비교할 때 ① `NodeId`·`SourceSpan`·`metadata.created_at`·`updated_at` 을 제외하고 ② 인라인 벡터는 **인접 동일 속성 런(run)을 병합한 뒤** 텍스트·속성 시퀀스를 비교한다. 이 projection 을 `structural_eq(a, b) -> bool` 로 코어에 두고 테스트가 이를 사용한다.
- **왕복 불변식:** 임의 `doc` 에 대해 `structural_eq(parse(serialize(doc))?, doc)`.
- **멱등 불변식:** `serialize(parse(serialize(doc))?)? == serialize(doc)?` (바이트 동일).
- **표기 손실 목록(문서화 의무):** 문서 단위 직렬화는 다음을 잃는다 — 표 여는 태그 별칭과 제목 구분자, 표 셀 구분자 원표기(공백4), `[HZ]`/`[HRZ]`, `*` 목록 표식, `# ` 관용 표기, 들여쓰기 공백4 표기, 주석 라인, 원본 빈 줄 개수. **이 목록은 [`docs/API.md`](../docs/API.md) 에 명시**하며, 표기 보존이 필요한 경로(표 편집·포맷)는 이 함수를 쓰지 않는다.

**오류 계약:** `SerializeError` 는 **타입화된 열거형**만 반환한다(예: `CellContainsDelimiter { row: usize, col: usize }`). 한국어 사용자 문구 생성은 **에디터 표면 계층의 책임**이며, 기존 [`table_editor.rs`](../pgml_editor/src/table_editor.rs:157) 의 문구는 표면에서 유지한다.

### 2.2 표 규칙 코어 승격 계약 (`S7-2a`·`S7-2b`)

1. 이동 대상 규칙: 여는 태그 별칭 판정(`TBL`/`TL`/`TB` 우선순위), 제목 구분자 3종(`(`/`:`/`;`)과 기본 폴백(`(`), 셀 이스케이프(G10/G11), 셀 내 구분자 포함 오류(D5), 탭 조인(G2), 빈 행 공백 유지.
2. [`TableEditViewModel::try_to_pgml_markup()`](../pgml_editor/src/table_editor.rs:157) 는 **위임만 남긴다** — 규칙 중복 구현을 삭제하고 뷰모델은 `TableNotation` 조립 + 오류 문구 변환만 수행한다.
3. **동작 무변경이 계약이다.** 승격 전후로 기존 `table_editor` 테스트(별칭 보존·구분자 오류·빈 셀)가 **한 줄도 수정 없이** 통과해야 한다. 통과하지 않으면 승격 실패로 간주하고 롤백한다.

### 2.3 경로 계층 계약 (`S7-1`)

| 용도 | 경로 | 오버라이드 |
|---|---|---|
| 사용자 설정 | `${XDG_CONFIG_HOME:-$HOME/.config}/pgml-editor/preferences.json` | `PGML_CONFIG_DIR` |
| 캐시·자동 저장 | `${XDG_CACHE_HOME:-$HOME/.cache}/pgml-editor/autosave/session.pgml` | `PGML_CACHE_DIR` |
| 리포 내 개발·테스트 산출물 | `.local_data/` (CWD 상대 유지) | `PGML_DATA_DIR` |

- **해석은 순수 함수여야 한다:** `PathResolver::resolve(env: &dyn Fn(&str) -> Option<String>)` 형태로 환경 조회를 주입해, GUI·파일시스템 없이 단위 테스트로 고정한다. `dirs` 크레이트는 **도입하지 않는다**(의존성 최소화).
- **마이그레이션:** 구 경로 `.local_data/.preferences` 가 존재하고 신 경로가 없으면 1회 **복사 → 검증(파싱 성공) → 마커 `.local_data/.migrated_v1` 생성**. 어느 단계든 실패하면 **구 경로를 계속 사용**하고 토스트 1회(`// i18n:S8`)로 알린다. 구 파일은 삭제하지 않는다(롤백 자산).
- **경계 선언:** 전역 규칙의 `.local_data` 는 "리포 로컬 개발·테스트 상태"로 축소 해석하며, **사용자 설정은 XDG** 로 나간다(사용자 확정 `D7=B`). 이 예외를 본 절이 정본으로 기록한다.

### 2.4 포맷 정규화 계약 (`S7-3`, `D5=A` 보수적)

**허용 규칙(전부)**

1. 개행 정규화: CRLF/CR → LF (기존 [`normalize_newlines()`](../pgml_editor/src/handlers/file.rs:65) 재사용).
2. 각 라인 **후행 공백·탭 제거**.
3. 연속 빈 줄을 **최대 1줄**로 축약.
4. 파일 **선두 빈 줄 제거**.

**금지 규칙(표기 보존)**

- 표 셀 구분자 변환(공백4 → 탭), 목록 표식 변환(`*`→`-`, `# `→`#. `), 들여쓰기 문자 변환(공백4 ↔ 탭), 태그 표기 변경(`[HZ]`→`[HR]`, `[TL]`→`[TBL]`).
- **파일 후행 개행 추가·제거** — Sprint 1 T6 의 "후행 개행 규칙"이 미확정이므로 이번 스프린트에서도 변경하지 않는다(별도 결정 대상).

**예외 구간(정규화 제외)**

| 구간 | 제외 이유 |
|---|---|
| `[CD]` ~ `[/CD]` 내부 | 코드의 후행 공백은 의미를 가진다(§1.3 · G9) |
| `[TL]`/`[TB]`/`[TBL]` ~ `[/TL]` 대응 내부 | 셀 개수가 구분자 개수로 결정되므로(§1.6.2 · G3) 후행 탭 트리밍은 **마지막 빈 셀 소실**을 유발한다 |

**불변식(테스트로 고정)**

- 구조 항등: 임의 입력 `x` 에 대해 `structural_eq(parse(format(x)), parse(x))`.
- 멱등: `format(format(x)) == format(x)`.
- 위 두 불변식을 **픽스처 전건**(`pgml_editor/tests/fixtures/*.pgml`)에 대해 실행한다.

**API:** `pgml::format::normalize_lines(raw: &[String]) -> Vec<String>` (순수, 라인 단위). 핸들러는 이 함수만 호출하고 **Undo 1스텝**으로 기록한다(기존 [`History`](../pgml_editor/src/handlers/history.rs:20) 스냅샷 경로 재사용, 라인 병합 비활성 = `push(state, None)`).

#### 부록 (2026-02, `S7-3a` 착수 실측 — 사용자 확정 `A안`)

계약 §2.4 의 **규칙 2(후행 공백 제거)** 와 **불변식 ①(`structural_eq`)** 은 문자 그대로는 양립하지 않는다. 실측 결과를 근거로 아래 2건을 **해석 고정**한다. 계약 문구(허용 4규칙·금지 규칙·예외 구간)는 **변경하지 않는다**.

| 실측 | 입력 | 결과 |
|---|---|---|
| 후행 공백은 AST 에 남는다 | `"Hello   \nworld"` vs `"Hello\nworld"` | 인라인 텍스트 `"Hello   "` vs `"Hello"` → `structural_eq = false` |
| 코드 블록 후행 공백 | `[CD]` 내부 `let x = 1;   ` | `false` (예외 구간이 필요한 이유) |
| 표 말미 빈 셀 | `A\tB\t`(3셀) vs `A\tB`(2셀) | `false` (예외 구간이 필요한 이유) |
| 빈 줄 3연속 vs 2연속 / 선두 빈 줄 | — | `true` — 규칙 3·4 는 무조건 안전 |

1. **구조 항등의 비교 함수:** 불변식 ①은 `structural_eq` 가 아니라 **포맷 전용 프로젝션** `pgml::format::trailing_ws_insensitive_eq` 로 판정한다(인라인 텍스트의 후행 공백을 무시). `structural_eq` 본체는 §2.1 계약이므로 **불변**이며 S7-2c 테스트도 무영향이다.
2. **예외 구간의 경계:** 예외 구간은 **여는 태그 라인과 닫는 태그 라인을 포함**한다. 근거 — 파서는 태그 뒤 잔여 공백을 코드 본문/표 셀 내용으로 흡수하므로(실측: `[CD]   ` → `code` 가 `"   "` 로 시작) 태그 라인을 트리밍하면 구조가 바뀐다.

> **잔여 위험(정직 기록):** 위 프로젝션은 인라인 텍스트에만 적용된다. 향후 파서가 인라인 외 필드(예: `ItemData` 류 파생 필드)에 라인 후행 공백을 반영하게 되면 불변식 ①이 다시 깨질 수 있다 — 그때는 계약 개정 대상이다.

### 2.5 자동 저장·복구 계약 (`S7-4`)

| 항목 | 확정 |
|---|---|
| 스냅샷 경로 | `§2.3` 의 캐시 경로 `autosave/session.pgml` + 메타 `autosave/session.json`(원본 경로·스냅샷 시각) |
| 기록 주기 | 편집 디바운스(150ms) 통과 후 **2초 idle**에서 1회, 최소 간격 **5초** 스로틀 |
| 판정 구조 | `AutosavePolicy { idle_ms, min_interval_ms }` + `should_snapshot(now, last_edit_at, last_snapshot_at, dirty) -> bool` — **순수 함수**, 시간을 인자로 주입 |
| 삭제 조건 | ① 정상 저장 성공 ② 신규 문서 생성 ③ 복구 프롬프트에서 **폐기** 선택 |
| 시작 시퀀스 | ① 경로 해석 ② prefs 로드 ③ 스냅샷 존재 검사 ④ **복구/폐기 프롬프트** ⑤ 문서 결정 ⑥ 핸들러 등록 |
| 순서 근거 | 복구가 시작 문서보다 **우선**한다. S8 의 로케일 로드는 ②와 ③ 사이에 삽입되므로, 시작 시퀀스를 **4개 이상의 작은 함수로 분해**해 S8 이 1지점만 수정하게 한다 |
| 복구 시 상태 | 복구 선택 시 `is_dirty = true`(저장 유도), 원본 경로 메타가 있으면 `document_path` 로 복원하되 **파일 쓰기는 하지 않는다** |

### 2.6 문자열 정책 (`S7-3` 예외 인벤토리)

S6~S7 규칙(신규 사용자향 문자열 창작 금지)의 **허용 예외는 아래로 한정**하며, 전부 `// i18n:S8` 마커를 부착한다.

| # | 위치 | 문자열 성격 | 비고 |
|:--:|---|---|---|
| 1 | 파일 메뉴 "포맷" 항목 라벨 | 신규 1건 | 기존 메뉴 라벨이 영어이므로 형식 통일해 영어로 두고 마커 부착 |
| 2 | 복구 프롬프트 제목·버튼(복구/폐기) | 신규 | rfd 대화상자 |
| 3 | 복구·마이그레이션 결과 토스트 | 신규 | 한국어 |
| 4 | 포맷 결과 토스트 | 신규 | 한국어 |

> 마감(`S7-5b`) 시 `grep -rn "i18n:S8"` 실행 결과로 이 표를 **실측 갱신**하고 회고에 기록한다. S8-4 sweep 의 입력은 이 표가 아니라 **grep 결과**다.

---

## 3. 마일스톤과 롤백 계약

각 마일스톤은 **독립 커밋 경계**이며, 경계마다 전체 게이트를 실행한다. 롤백은 "해당 커밋 revert" 만으로 성립해야 하며, 그것이 성립하지 않는 변경은 마일스톤에 넣지 않는다.

```mermaid
flowchart TD
    M0[M0 계약 동결 문서만] --> M1[M1 경로 계층 S7-1a S7-1b]
    M1 --> M2[M2 표 규칙 승격 S7-2a S7-2b]
    M2 --> M3[M3 문서 직렬화기 S7-2c]
    M3 --> M4[M4 포맷 명령 S7-3a S7-3b]
    M4 --> M5[M5 자동 저장 복구 S7-4a S7-4b S7-4c]
    M5 --> M6[M6 설정 배선 및 마감 S7-5a S7-5b]
    M1 -.롤백 시 마커 삭제로 구 경로 복귀.-> R1[구 .local_data 사용]
    M2 -.동작 무변경 리팩터링.-> R2[revert 안전]
    M4 -.메뉴 항목 및 핸들러만 revert.-> R3[코어 함수 잔존 무해]
```

| 마일스톤 | 태스크 | 게이트 | 롤백 절차 | 되돌아가는 파일 |
|:--:|---|---|---|---|
| `M0` | `S7-0` | 문서 링크 점검 | 단일 커밋 revert | 본 문서, `project_backlog.md`, `kanban.md` |
| `M1` | `S7-1a`,`S7-1b` | 전체 게이트 | 커밋 revert + `.local_data/.migrated_v1` 삭제 → 구 경로 재사용(구 파일 미삭제 계약) | `paths.rs`(신규), `config.rs` |
| `M2` | `S7-2a`,`S7-2b` | 전체 게이트 + **기존 표 테스트 무수정 통과** | 커밋 revert (동작 무변경이므로 안전) | `pgml/src/serialize/`(신규), `table_editor.rs` |
| `M3` | `S7-2c` | 전체 게이트 | 커밋 revert (호출자 없는 신규 모듈) | `pgml/src/serialize/document` 계열 |
| `M4` | `S7-3a`,`S7-3b` | 전체 게이트 | 메뉴 항목·핸들러 커밋 revert — 코어 `format` 모듈은 잔존해도 무해 | `handlers/format`, `editor.slint` |
| `M5` | `S7-4a`,`S7-4b`,`S7-4c` | 전체 게이트 | `main.rs` 훅 revert + 스냅샷 파일 삭제 | `autosave.rs`(신규), `main.rs`, `handlers/` |
| `M6` | `S7-5a`,`S7-5b` | 전체 게이트 + 문서 동기화 | 커밋 revert | `handlers/mod.rs`, `docs/`, `plans/` |

**마일스톤 완료 규칙**

1. 게이트 실행 → 출력 수치를 [`plans/project_backlog.md`](project_backlog.md) 원장 해당 행 `완료 기록` 칸에 1줄 기록.
2. 원장 상태를 `[Done]` 으로 전이(보드 `kanban.md` 행은 삭제 — Vaporization).
3. 롤백 절차를 실행해 **보지 않고도** 되돌릴 수 있는지 파일 목록을 갱신한다(추정 금지).
4. 게이트 실패 시 다음 마일스톤 착수 금지(WIP=1).

---

## 4. 리스크 및 완화

| # | 리스크 | 완화 |
|:--:|---|---|
| R1 | 표기 손실을 "왕복 보존"으로 오표기 | §2.1 의 `structural_eq` projection + 표기 손실 목록 문서화 + 완료 기준 문구를 "구조 왕복"으로 명시 |
| R2 | 포맷이 표 마지막 빈 셀·코드 공백을 파괴 | §2.4 예외 구간 2종 + `structural_eq` 불변식을 픽스처 전건에 실행 |
| R3 | XDG 이전으로 설정 소실 | 구 파일 **미삭제** + 검증 후 마커 + 실패 시 구 경로 폴백 + 토스트 |
| R4 | `main.rs` 시작 시퀀스가 D7·D9·S8 로케일 3중 개정 지점이 됨 | 시작 시퀀스를 4개 함수로 분해, 각 단계에 단일 책임 부여 |
| R5 | 직렬화 규칙이 `table_editor` 와 이원화 | §2.2-2 위임화 + 규칙 중복 삭제 + 기존 테스트 무수정 통과를 계약으로 고정 |
| R6 | 신규 문자열이 규칙을 우회 | §2.6 인벤토리 4건 한정 + `// i18n:S8` 마커 + 마감 시 grep 실측 |
| R7 | GUI 실동작 미검증(복구 프롬프트·포맷 메뉴·설정 화면) | `S4-8` 승계 목록에 3항목 추가 — **완료 선언은 사용자만 가능**(`F4`) |

---

## 5. 비포함(명시적 이관)

| 항목 | 목적지 |
|---|:--:|
| 최근 문서 저장소·Recent/Explorer/Guide/Cloud 패널 (`R7`, `D6`) | Sprint 8 `S8-1`·`S8-2` |
| i18n 코어 `tr()` + 로케일 JSON + 전량 치환 sweep (`R26`, `D8=B`) | Sprint 8 `S8-3`·`S8-4` |
| Slint 최소 스모크 (`R25`, `D10`) | Sprint 8 `S8-5` |
| AST 표기 필드 확장(`Table.alias` 등) | **미채택**(`D-S7-1=A`) — 필요 시 별도 ADR |
| 파일 후행 개행 규칙 확정 | 별도 결정(Sprint 1 T6 잔여) |
| `S6F-B` 중첩 허용 블록 확장 | 원장 `[Carried]` 유지 |
| `S4-8` GUI 수동 검증 | 사용자 수행(승계) |
