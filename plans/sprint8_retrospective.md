# Sprint 8 회고 — UI 표면 완성 · 언어 정책 · UI 게이트

> **계약 SSOT:** [`plans/sprint8_decision_record.md`](sprint8_decision_record.md) — `D-S8-1=A` ~ `D-S8-5=A` 전 항목 A 동결
> **경계:** [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md:101) §5
> **게이트 정의:** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
> **문서 배치 규칙:** `D-S7-5=A` 에 따라 `plans/`(계획·회고) · `docs/`(커밋 문서) 로 고정한다. 본 문서가 S8 회고의 정본이다.

---

## 1. 종료 게이트 (실행 출력 기준)

| 항목 | 결과 |
|---|---|
| `cargo build --workspace` | 성공 — 경고 **0** |
| `cargo test --workspace` | **375 passed / 0 failed** (S7 종료 334 → S8-3 359 → S8-4 371 → **S8-5 375**) |
| `cargo clippy --workspace --all-targets -- -D warnings` | 경고 **0** |

**테스트 증가 내역(+16):** `i18n` 2(`tr_fmt` 치환·인자 누락 시 `{name}` 보존) · `i18n::catalog` 2(계층 분할·`build()` 매핑 누락 검출) · `i18n_sweep_test` 8(하드코딩 스캔 5 + 키 계약 3) · `slint_smoke_test` 4(콜백 1:1 · 어댑터 불변식 3).

**미완료(정직 기록):** GUI 실동작 3항목(로케일 전환 실표시 · Recent 클릭 열기 · 패널 표시)은 여전히 **수동 검증 대기**이며, 완료 선언 권한은 사용자에게만 있다(`S4-8` 승계 · `F4`).

---

## 2. 마일스톤별 결과

| ID | 내용 | 결과 |
|---|---|---|
| `S8-0` | ADR-S8 동결 + 보드 시드 + 링크 실측 정정 | `[Done]` |
| `S8-1` | 최근 문서 저장소(`recent.rs`) + Recent 패널 | `[Done]` — 344 passed |
| `S8-2` | Explorer 패널 + `document_path_label()` 순수 함수 | `[Done]` — 346 passed |
| `S8-3` | i18n 코어 + `Strings` + `Preferences.language` + 폴백 | `[Done]` — 359 passed |
| `S8-4` | **전량 치환 sweep** + 잔존 영문 검사 | `[Done]` — 371 passed |
| `S8-5` | Slint 최소 스모크(콜백 1:1 · 어댑터 불변식 · 필드 수) | `[Done]` — 375 passed |
| `S8-6` | 마감(게이트 전구간 · `docs/` 동기화 · 회고) | `[Done]` — 375 passed |

### `S8-4` — 카탈로그 규모

| 계층 | 키 수 | 소비자 |
|---|---:|---|
| `SLINT_KEYS` | 58 | `Strings` → `editor.slint` 표면 라벨 |
| `RUST_ONLY_KEYS` | 31 | `EditorHandlers::tr` / `tr_fmt` → 토스트·rfd 대화상자 |
| **`KEYS` 합계** | **89** | `assets/locales/{ko,en}.json` 과 1:1 |

---

## 3. 결함·교훈 (초록 게이트 뒤에 남은 것)

| # | 결함 | 원인 | 규칙 승격 |
|---|---|---|---|
| `F1` | `EditorCanvas` 안에서 `root.strings` 를 쓰자 Slint 컴파일 실패 | `root` 는 **그 컴포넌트**의 root 다. 표면 라벨이 하위 컴포넌트로 내려가면 배선이 필요하다 | **R-E** |
| `F2` | 스윕 스캐너가 `tooltip-text:` 의 꼬리 `text:` 를 오탐할 수 있었다 | 부분 문자열 검색만으로 "리터럴 대입"을 판정 | **R-D** |
| `F3` | 도구로 JSON 을 치환했을 때 `\n` 이스케이프가 **리터럴로** 파일에 들어가 ko 카탈로그 전체가 파싱 실패 | 카탈로그가 통째로 `unwrap_or_default()` 로 비면서 14개 테스트가 동시에 실패 → **원인이 가려졌다** | **R-F** |
| `F4` | 시작 직후 **가짜 성공 토스트**("Formatting saved", `show-toast: true` 기본값)가 떠 있었다 | 시안 단계의 정적 기본값이 제품 기본값으로 남음 | **R-G** |
| `F5` | `export_document()` 가 한국어 문구를 **반환**해 로케일을 탈 수 없었다 | 실패 정책과 문구를 같은 함수가 소유 | **R-C** |
| `F6` | 스윕의 "허용 목록" 이 사실상 탈출구가 될 수 있었다 | 목록을 사람이 관리 | **R-A** |

### 승격된 규칙

- **R-A — 문구는 카탈로그 키만.** 사용자향 문자열을 코드·`.slint` 에 두지 않는다. 강제 수단은 리뷰가 아니라 **테스트**(`i18n_sweep_test`)다.
- **R-B — 어순 흡수는 자리표시자로.** 문구 **전체**가 카탈로그 소유이고 호출부는 `{이름}` 인자만 넘긴다. "접두어 + 값" 분해는 로케일을 바꾸면 깨진다.
- **R-C — 순수 함수는 로케일 중립.** 판정·변환 함수는 문구 대신 **종류/키**(`ExportError::toast_key`)를 돌려주고, 문구 조립은 표면 계층(핸들러)이 한다.
- **R-D — 문자열 목록을 사람이 관리하지 않는다.** 목록은 낡는다. `.slint` 원문을 스캔해 하드코딩을 0 으로 만든다. 스캐너는 "리터럴 대입"만 잡아야 하므로 이전 문자 검사와 종결자(`;`) 확인이 필수다.
- **R-E — 표면 라벨의 하위 컴포넌트 배선.** 라벨이 필요한 컴포넌트는 `in property <Strings> strings` 를 **명시적으로** 받고, 인스턴스화 지점에서 `strings: root.strings` 로 넘긴다. 상위 root 를 암묵 참조하지 않는다.
- **R-F — 카탈로그 변경 후 JSON 유효성 검사를 먼저.** 카탈로그가 통째로 비면 모든 i18n 테스트가 한꺼번에 실패해 원인이 흐려진다. 기계적 치환 직후 `python3 -c "json.load(...)"` 로 1회 검증한다.
- **R-G — "아무 일도 없었는데 성공" 금지.** 알림 기본값은 `show-toast: false` + 빈 문구다. 토스트는 Rust 가 실제 사건에만 켠다.

---

## 4. 검증 자산 (새로 생긴 것)

| 파일 | 고정하는 것 |
|---|---|
| [`i18n_sweep_test.rs`](../pgml_editor/tests/i18n_sweep_test.rs) | `.slint` 3파일 하드코딩 라벨 **0** · 툴팁 로케일 바인딩 · 대화상자 리터럴 대입 금지 · 창 제목 유일성 · `Strings` 필드 수 = `SLINT_KEYS` · ko/en 키 집합 1:1 · en 에 한글 0 |
| [`slint_smoke_test.rs`](../pgml_editor/tests/slint_smoke_test.rs) | `MainWindow` callback 선언 ↔ `ui.on_*` 등록 **1:1**(33/33) · `document_to_line_model` 행 수·원문 보존 |
| `i18n::catalog` 단위 테스트 | `SLINT_KEYS + RUST_ONLY_KEYS = KEYS` 분할 · `build()` 매핑 누락 시 키 원문이 남지 않음 |

> **왜 콜백 1:1 이 테스트인가:** 선언만 하고 등록하지 않으면 **컴파일은 통과하고 클릭만 조용히 무시된다.** 이 침묵을 실패로 바꾸는 것이 유일한 방어다.

---

## 5. 이월

| 항목 | 사유 | 승계 |
|---|---|---|
| GUI 실동작 3항목 | 헤드리스 게이트로 검증 불가 | `S4-8` 수동 체크리스트 |
| `S8-4` 이후 신규 사용자향 문자열 | 규칙 해제 조건 충족 — 카탈로그 경유가 유일 경로 | `i18n_sweep_test` 가 상시 강제 |
