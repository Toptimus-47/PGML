# Sprint 6 · 7 · 8 분할 확정안 — 구조 확장의 3단 분해

> **문서 유형:** 분할 계획(SSOT) — Sprint 6/7/8의 경계·이관·의존 순서를 고정한다.
>
> **출처(결정):** [`plans/sprint6_decision_dashboard.html`](sprint6_decision_dashboard.html) · 사용자 확정 코드
> **`Sprint6 D1=A D2=A D3=A D4=A D5=A D6=A D7=B D8=B D9=A D10=A`**
>
> **개정 사유:** 확정 코드 중 `D8=B`(Rust `tr()` + 로케일 JSON)가 대시보드가 상정한 A안(한국어 하드코딩)보다
> 무겁고, 대시보드 자신이 B안 리스크로 *"Slint property 주입으로 UI 배선 대량 수정 / 스프린트 규모 급증"* 을
> 명시했다(HTML D8 카드). 이에 **D1을 "전체 7항목 순차"에서 "코어 한정 + 7/8 분할"로 개정**하고,
> 사용자 허가(Sprint 7·8 연장)에 따라 나머지를 3개 스프린트로 분해한다.
>
> **상위 문서:** [`plans/sprint_roadmap.md`](sprint_roadmap.md:149) · **S6 계약:** [`plans/sprint6_decision_record.md`](sprint6_decision_record.md)
>
> **공통 검증 게이트(모든 스프린트):** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets` (경고 0, 테스트 전체 통과) · **WIP = 1** · 완료 태스크는 칸반에서 즉시 제거(Vaporization).

---

## 1. 확정 코드의 분할 함의

| 결정 | 확정 | 분할에 미치는 영향 |
|:--:|:--:|---|
| D1 | A → **개정** | 원 A안 = 7항목 단일 스프린트. 개정 = "ADR 선행 + 코어 한정" 원칙만 유지하고 범위는 S6로 절단 |
| D2 | A | 탭 1개 = 1단계(정본), 공백 4개 = 읽기 관용 → **lexer/parser/AST** 축 (S6) |
| D3 | A | raw 1줄 = `ProcessedLine` 1개 + `indent_level` → **렌더러 + Slint 타입** 축 (S6) |
| D4 | A | `pgml` 코어 `serializer` + 표 규칙 승격 → **코어 I/O** 축 (S7). 중첩 AST 확정(S6) 이후에만 성립 |
| D5 | A | 보수적 정규화(구조만) → serializer의 소비자 = **포맷 명령** (S7) |
| D6 | A | `.local_data/recent.json` → **UI 소비자(Recent 패널)와 동일 스프린트** (S8) |
| D7 | B | XDG 이전 + 마이그레이션 → **경로 계층** 축 (S7). `D8=B`의 로케일 경로가 여기에 의존 |
| D8 | **B** | Rust `tr()` + 로케일 JSON = **UI 배선 전량 변경** → 표면 확정 후인 S8. **가장 무거운 단일 항목** |
| D9 | A | 주기 스냅샷 + 복구 프롬프트 → **시작 시퀀스** 축 (S7). D7과 `main.rs`를 공유 |
| D10 | A | Slint 최소 스모크 → **표면 확정 후** (S8) |

### 1.1 `D8=B`가 경계를 바꾸는 이유(실측)

| 근거 | 현행 코드 | `D8=B`가 요구하는 변경 |
|---|---|---|
| [`types.slint`](../pgml_editor/ui/types.slint:4) | `SpanData`·`WrappedRow`만 존재. 문자열 컨테이너 없음 | `Strings` 구조체 신설 + `MainWindow`의 `in-out property <Strings>` |
| [`editor.slint`](../pgml_editor/ui/editor.slint:526) | 라벨이 전부 인라인 리터럴(`WORKSPACE`, `Open File` …) | **모든 라벨을 `strings.*` 바인딩으로 교체**하는 전량 sweep |
| [`config.rs`](../pgml_editor/src/config.rs:22) | CWD 상대 `.local_data/.preferences`, 언어 필드 없음 | `Preferences.language` 추가 + 로케일 JSON 위치 = **XDG(D7=B) 의존** |
| [`main.rs`](../pgml_editor/src/main.rs:12) | prefs 로드 → 시작 문서 → 핸들러 등록 | 로케일 로드가 시작 시퀀스에 편입 → **D7·D9와 같은 지점 3중 개정 위험** |

→ i18n은 "마감 문구 작업"이 아니라 **UI 배선 변경 + 설정 경로 의존**을 가진 구조 변경이다.
따라서 순서는 **위험 격리 → I/O 계층 → UI 표면·언어**가 되어야 하며, 이것이 3분할의 근거다.

---

## 2. 분할 원칙 (경계를 긋는 3규칙)

1. **위험 격리:** raw 1:1 매핑 불변식을 건드리는 작업(중첩)은 그 **안전망(픽스처·회귀)** 과 같은 스프린트에 둔다. 원인 분리가 불가능한 두 대수술(중첩 + 직렬화)을 한 스프린트에 두지 않는다.
2. **공유 지점 1회 개정:** 같은 파일·같은 시작 시퀀스를 건드리는 항목은 한 스프린트로 모은다(`config.rs`/`main.rs` 축 = D7·D9).
3. **표면 확정 후 전량 치환:** 전 UI 문자열을 바꾸는 작업(i18n)은 UI 표면(사이드바 패널·메뉴)이 확정된 뒤에만 수행한다. 먼저 치환하면 패널 추가마다 재작업이 발생한다.

---

## 3. Sprint 6 — 문법 확장 + 불변식 고정

**목표:** 중첩 목록·인용문을 명세와 파서·렌더러 전 구간에서 지원하고, raw 1:1 매핑 불변식을 픽스처로 고정한다. **UX 표면 신설 없음**(직렬화기·포맷터·i18n·자동 저장 전부 이관).

| ID | Task | 우선순위 | 대상 |
|:--:|---|:--:|---|
| `S6-1` | ADR-S6 개정: `D2=A`/`D3=A` 동결, 명세 §1.4·§1.5 중첩 규칙 신설, `D4`/`D5` 계약 선언(구현은 S7), `D8=B` 이관 명시 | 상 | [`plans/sprint6_decision_record.md`](sprint6_decision_record.md), [`docs/LANGUAGE_SPEC.md`](../docs/LANGUAGE_SPEC.md) |
| `S6-2` | lexer 들여쓰기 인식 + parser 중첩 파싱 — `Token::{UnorderedList, OrderedList, BlockQuote}{ indent }`, [`parse_list()`](../pgml/src/parser/block.rs:223)·[`parse_blockquote()`](../pgml/src/parser/block.rs:245) 재귀화 | 상 | [`lexer/mod.rs`](../pgml/src/lexer/mod.rs:157), [`parser/block.rs`](../pgml/src/parser/block.rs:223) |
| `S6-3` | 렌더 평탄화 + `indent_level` 전파 — 비-Paragraph 자식 폐기 제거([`render_list_block()`](../pgml_editor/src/ui/list.rs:19)), [`list_raw_line_count()`](../pgml_editor/src/ui/list.rs:10) 재귀 계산, [`quote.rs`](../pgml_editor/src/ui/quote.rs:10) 정합, Slint `LineData.indent-level` 추가 | 상 | [`ui/list.rs`](../pgml_editor/src/ui/list.rs:10), [`process_line.rs`](../pgml_editor/src/process_line.rs), [`types.slint`](../pgml_editor/ui/types.slint:4), [`editor.slint`](../pgml_editor/ui/editor.slint) |
| `S6-4` | 실제 PGML 픽스처 확대(`R24`/`F2`) + "평탄화 순서 = raw 줄 순서" 회귀 테스트 + `escape_html` 정책 명문화(`R14`/`F1`) | 상 | `pgml_editor/tests/fixtures/`, [`docs/API.md`](../docs/API.md) |

**완료 기준**
- 중첩 목록·인용문이 파싱되어 깊이가 `indent_level` 로 전달됨
- 렌더 `Vec<ProcessedLine>` 길이 = 블록 점유 raw 줄 수 (평탄화 순서 회귀 테스트로 고정)
- 명세 §1.4·§1.5 에 중첩 규칙이 존재하고 파서 동작과 1:1 대응
- `sample_*` XML mockup 은 mock_parser 전용으로 유지, 실제 문법 픽스처 2종 이상 추가
- 게이트: `build`/`test`/`clippy` 경고 0

**S6 비포함(명시적 이관):** 직렬화기·포맷터(S7) · XDG(S7) · 자동 저장/복구(S7) · 최근문서/사이드바 패널(S8) · i18n(S8) · Slint 스모크(S8) · `S4-8` GUI 수동 검증(사용자 수행, `F4`).

---

## 4. Sprint 7 — 문서·설정 I/O 계층

**목표:** 문서를 "다시 쓰고(직렬화) 정규화하며(포맷)", 설정·세션을 "경로 정책에 따라 안전하게 보관·복구"하는 **단일 I/O 계층**을 만든다. UI 표면 신설 없음.

| ID | Task | 우선순위 | 대상 |
|:--:|---|:--:|---|
| `S7-1` | 경로 모듈 + XDG 이전(`D7=B`) — `.local_data`(캐시·임시) vs XDG(사용자 설정) 경계 확정, 구 경로 마이그레이션, [`config.rs`](../pgml_editor/src/config.rs:22) 개정 | 상 | 신규 `paths.rs`, [`config.rs`](../pgml_editor/src/config.rs:22) |
| `S7-2` | `pgml::serializer` 승격(`D4=A`) — 문서 단위 AST→PGML, 표 규칙(G2 탭 정본·G3 셀 수·G4 별칭 보존) 코어 이동, [`try_to_pgml_markup()`](../pgml_editor/src/table_editor.rs:157) 위임화, S6 픽스처 왕복 테스트 | 상 | 신규 `pgml/src/serializer.rs`, [`table_editor.rs`](../pgml_editor/src/table_editor.rs:157) |
| `S7-3` | 포맷 명령(`D5=A` 보수적 정규화) — 구조만 정규화·표기 보존, 실행 취소 1스텝 | 중 | `handlers/`, [`editor.slint`](../pgml_editor/ui/editor.slint) 메뉴 |
| `S7-4` | 자동 저장·복구(`D9=A`) — `.local_data/autosave/session.pgml` 주기 스냅샷(디바운스 재사용), 시작 시 "복구/폐기" 프롬프트, 정상 저장·새 문서 시 삭제 | 상 | [`handlers/file.rs`](../pgml_editor/src/handlers/file.rs), [`handlers/mod.rs`](../pgml_editor/src/handlers/mod.rs), [`main.rs`](../pgml_editor/src/main.rs:12) |
| `S7-5` | `settings-opened` Rust 배선 + 신규 문자열 0 인 메뉴 잔여 항목(`R8` 부분) | 중 | [`handlers/mod.rs`](../pgml_editor/src/handlers/mod.rs), [`editor.slint`](../pgml_editor/ui/editor.slint) |

**완료 기준**
- `AST → PGML → AST` 왕복에서 S6 픽스처가 의미·표기 보존(왕복 테스트 통과)
- 포맷 실행 후 문서 구조만 정규화되고 셀 별칭·탭 구분자는 보존됨, 1회 Undo로 원복
- 설정이 사용자 설정 경로(XDG)에 저장되고 실행 디렉터리와 무관하게 동일 값을 읽음, 구 경로 데이터 1회 마이그레이션
- 편집 중 강제 종료 후 재시작 시 복구 프롬프트가 표시되고, 폐기 선택 시 스냅샷이 삭제됨
- 게이트: `build`/`test`/`clippy` 경고 0

**S7 비포함:** 최근문서·사이드바 패널(S8) · i18n(S8) · Slint 스모크(S8).

---

## 5. Sprint 8 — UI 표면 완성 + 언어 정책 + UI 게이트

> **개정(S7 종료 시):** 아래 `S8-1` 의 최근 문서 경로 `.local_data/recent.json` 은 **경로 정책 확정 이전 문구**다. S7 `D-S7-2=A`(사용자 상태 = XDG, `.local_data` = 리포 내 개발·테스트 전용)에 따라 [`plans/sprint8_decision_record.md`](sprint8_decision_record.md) `D-S8-1=A` 가 **캐시 경로(`${XDG_CACHE_HOME}/pgml-editor/recent.json`)** 로 개정한다. S8 계약 정본은 ADR-S8 이다.

**목표:** 사이드바 Placeholder 를 실제 데이터로 채우고, `D8=B` 언어 체계를 도입해 전 사용자향 문자열을 단일 테이블로 통합하며, Slint 최소 스모크로 표면 회귀를 막는다.

| ID | Task | 우선순위 | 대상 |
|:--:|---|:--:|---|
| `S8-1` | 최근 문서 저장소(`D6=A`) + Recent 패널(`R7`) — `recent.json`(경로는 **ADR-S8 `D-S8-1=A`**: `${XDG_CACHE_HOME}/pgml-editor/recent.json`), 열기/저장 시 기록, 목록 클릭 시 열기 | 상 | 신규 `recent.rs`, [`editor.slint`](../pgml_editor/ui/editor.slint:492) |
| `S8-2` | 사이드바 잔여 패널(`Explorer`/`Guide`/`Cloud`) 최소 구현(`R7`/`R8` 잔여) | 중 | [`editor.slint`](../pgml_editor/ui/editor.slint:492) |
| `S8-3` | i18n 코어(`D8=B`) — `tr()` + 로케일 JSON 로더, `Strings` 구조체 + `in-out property <Strings>`, `Preferences.language`, 로딩 실패 폴백 | 상 | 신규 `pgml_editor/src/i18n/`, 신규 `pgml_editor/assets/locales/{ko,en}.json`, [`types.slint`](../pgml_editor/ui/types.slint:4), [`startup.rs`](../pgml_editor/src/startup.rs:153) |
| `S8-4` | 전량 치환 sweep — 사이드바·설정·메뉴·다이얼로그·툴팁을 `strings.*` 바인딩으로 교체, **잔존 영어 검사** 통과 | 상 | [`editor.slint`](../pgml_editor/ui/editor.slint), [`theme.slint`](../pgml_editor/ui/theme.slint) |
| `S8-5` | Slint 최소 스모크(`D10=A`) — 미리보기/네비게이션 표면 회귀 + 불변식 재확인 | 중 | `pgml_editor/tests/` |

**완료 기준**
- Recent/Explorer/Guide/Cloud 패널이 빈 Placeholder 가 아니라 데이터·동작을 가짐
- 사용자향 문자열이 ko 로케일에서 100% 한국어, en 으로 전환하면 영어 (키 누락 시 폴백 동작)
- 신규 UI 문자열은 반드시 로케일 테이블 경유(하드코딩 0) — 잔존 영문 검사로 강제
- Slint 스모크 통과 + 전 스프린트 게이트 경고 0

**S8 비포함:** `S4-8` GUI 수동 검증(사용자 수행, `F4`).

---

## 6. 의존성

```mermaid
flowchart TD
    S5[Sprint 5 종료] --> S6[Sprint 6 문법 확장]
    S6 --> S7[Sprint 7 문서 설정 IO 계층]
    S7 --> S8[Sprint 8 UI 표면 언어 게이트]
    S6 -.픽스처가 직렬화 왕복 기준.-> S7
    S7 -.XDG 경로와 시작 시퀀스 제공.-> S8
    S6 -.indent_level Slint 계약.-> S8
```

| 의존 | 내용 | 위반 시 결과 |
|---|---|---|
| S6 → S7 | 중첩 AST 확정 + 픽스처가 serializer 왕복 기준 | 중첩 미확정 상태의 직렬화기는 재작성 필요 |
| S7 → S8 | XDG 설정 경로(`Preferences.language`)·`main.rs` 시작 시퀀스 | 로케일 위치·복구 프롬프트가 같은 지점에서 충돌 |
| S6 → S8 | `ProcessedLine.indent_level` Slint 계약 | 사이드바 패널 추가 후 재작업 |
| S7 `S7-2` → `S7-3` | serializer → 포맷 명령 | 포맷이 자체 직렬화 규칙을 중복 구현 |

---

## 7. 요구사항 재배치 (누락 0 검증)

| ID | 요구사항 | 원래 | 변경 후 | 재배치 사유 |
|:--:|------|:--:|:--:|---|
| R11 | 중첩 목록·인용문 파싱 | 6 | **6** | 문법 축의 본체 |
| R14 | escape_html 정책 | 6 | **6** | 코드 무수정·문서 1건 — 코어 스프린트에 동승 |
| R24 | 실제 PGML 픽스처 확대 | 6 | **6** | 중첩 회귀의 안전망은 보호 대상과 동일 스프린트 |
| R13 | PGML 직렬화기/포맷터 | 6 | **7** | 중첩 AST 확정 후 소비자로 투입 |
| R28 | 자동 저장/크래시 복구 | 6 | **7** | `main.rs` 시작 시퀀스·경로 모듈을 D7과 공유 |
| R8 | 메뉴(☰)·사이드바 동작 | 6 | **7(부분) + 8(잔여)** | `settings-opened` 배선은 문자열 0(S7), 신규 패널은 표면 작업(S8) |
| R7 | 사이드바 Placeholder 실제화(최근 문서/설정) | 6 | **8** | 최근문서 저장소는 소비자(패널)와 동일 스프린트 |
| R26 | i18n/문구 정책(`D8=B`) | 6 | **8** | 전량 치환은 UI 표면 확정 후 1회 수행 |
| R25 | Slint UI 자동화·불변식 회귀 | 6 | **8** | 표면 확정 후 테스트를 작성해야 재작성 0 |
| — | XDG 설정 경로(ADR-004 D2) | (미해소) | **7 (`D7=B`)** | 경로 정책 1회 개정으로 봉인 |

---

## 8. 기각한 경계와 사유

| 기각안 | 왜 채택하지 않았는가 |
|---|---|
| 직렬화기(R13)를 S6에 포함 | 중첩·직렬화 실패가 같은 스프린트에서 섞이면 원인 분리가 불가. 직렬화기는 raw 1:1 불변식이 **고정된 뒤** 소비자로 붙어야 하며, S6 픽스처가 그 왕복 기준이 된다 |
| 자동 저장(D9)을 S8로 이동 | S8은 i18n 전량 치환 + 신규 패널 + 스모크로 이미 최대 규모. 또한 `main.rs` 시작 시퀀스를 D7·D9·로케일이 각각 건드리므로 D7·D9를 같은 스프린트에 두어 **1회만** 개정 |
| i18n을 S6 또는 S7 선행 | 표면(사이드바 패널·메뉴)이 아직 변한다. 먼저 치환하면 신규 라벨마다 재작업 — 대시보드 D8-B안 리스크("UI 배선 대량 수정 / 규모 급증")가 그대로 실현됨 |
| 최근문서 저장소(D6)를 S7로 | 저장소의 유일 소비자가 Recent 패널이므로 분리 이득 0. S7은 순수 I/O 계층, S8은 표면 계층이라는 축이 흐려진다 |
| 4개 스프린트로 추가 분할 | 사용자 허가 범위(7·8)를 초과. 총 14개 태스크는 3개 스프린트(S6 4 · S7 5 · S8 5)로 WIP=1 하에서 수용 가능 |

---

## 9. 리스크 및 완화

| # | 리스크 | 완화 |
|:--:|---|---|
| S1 | S6~S7 동안 사용자향 영어 UI **규칙 위반 지속** | 신규 사용자향 문자열 창작 금지(토스트는 기존 한국어 재사용), 불가피하면 `// i18n:S8` 마커 부착 → S8 sweep 대상 강제 수집 |
| S2 | 중첩 도입으로 raw 1:1 매핑 회귀 | "평탄화 순서 = raw 줄 순서" 회귀 테스트 + S6-4 픽스처 |
| S3 | XDG 이전으로 설정 소실 | 구 경로 1회 마이그레이션 + 마이그레이션 실패 시 구 경로 폴백(토스트) |
| S4 | 직렬화기·`table_editor` 규칙 이원화 | 코어 단일 구현 승격 후 `table_editor` 는 위임만 남김(중복 규칙 삭제) |
| S5 | 포맷 실행의 대량 diff | `D5=A` 보수적 정규화(구조만) + Undo 1스텝 |
| S6 | i18n 키 누락·로딩 실패 | ko 폴백 + 잔존 영문 검사 + 키 누락 시 원문 키 반환 |
| S7 | 3개 스프린트 누적 중 WIP 훼손 | 태스크 완료 즉시 칸반 제거, 태스크별 `build`/`test`/`clippy` 게이트 |

---

## 10. 후속 산출물 규칙

1. **S6 착수 전:** [`plans/sprint6_decision_record.md`](sprint6_decision_record.md) 동결 + `kanban.md` 에 `S6-1`~`S6-4` 시드 (완료).
2. **S6 종료 시:** 마감 기록(테스트 수치·미검증 항목) 후 `S7` decision record 를 본 문서 §4에서 파생.
3. **S7 종료 시:** 동일 방식으로 `S8` decision record 를 §5에서 파생. — ✅ 완료: [`plans/sprint8_decision_record.md`](sprint8_decision_record.md) (S7 마감 시 파생, `S8-1` 경로 개정 포함)
4. **대시보드 동기화:** [`plans/sprint6_decision_dashboard.html`](sprint6_decision_dashboard.html) / `.md` 는 본 분할을 반영해 D1 개정·`D8=B` 확정을 표기한다.
5. **`S4-8`(GUI 수동 검증):** 세 스프린트 동안 승계 유지 — 완료 선언은 사용자만 가능(`F4`).
