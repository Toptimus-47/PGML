# Sprint 7 회고 — 문서·설정 I/O 계층 (마감)

> **스프린트 계약(SSOT):** [`plans/sprint7_decision_record.md`](sprint7_decision_record.md) · **경계:** [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md:78) §4 · **원장:** [`plans/project_backlog.md`](project_backlog.md)
> **문서 배치 규칙(`D-S7-5=A`):** 설계·회고는 `plans/`, 언어·API SSOT 는 `docs/`. `Documents/` 는 **부재 상태를 유지**하며 만들지 않는다 — 과거 스프린트가 인용한 `Documents/*_Retrospective.md` 링크는 여전히 해소 불가이며, 이 문서가 그 대체 정본이다.

---

## 1. 마감 요약 (실행 출력 기준)

| 항목 | 결과 |
|---|---|
| `cargo build --workspace` | 성공 |
| `cargo test --workspace` | **334 passed / 0 failed** (pgml 122 · pgml_editor 173 · forced_kill 5 · format_invariant 3 · integration 10 · italic 3 · mock 3 · nested 11 · wrap 4) |
| `cargo clippy --workspace --all-targets -- -D warnings` | **경고 0** |
| 테스트 증가 | 착수 전 225 → 종료 **334** (**+109**) |
| S7 잔여 3건 | `S7-4c` ✅ · `S7-5a` ✅ · `S7-5b` ✅ (보드 카드 vaporize) |
| **미검증** | GUI 실동작 3항목 — 복구 프롬프트 실표시·포맷 메뉴 동작·설정 화면 값 표시 → `S4-8` 수동 검증으로 승계 (`F4`: 완료 선언은 사용자만) |

**게이트 실측 이력(마일스톤별, 원장 정본):** M1 238 → M2 248 → M3 262 → M4 287 → M5(`S7-4b`) 321 → **M5(`S7-4c`)+M6(`S7-5a`) 334**.

---

## 2. 마일스톤 결과

| 마일스톤 | 태스크 | 결과 | 롤백 자산 |
|:--:|---|---|---|
| `M0` | `S7-0` | ADR-S7 동결 + 보드 시드 | 문서 3건 |
| `M1` | `S7-1a`,`S7-1b` | `paths.rs` 주입식 리졸버(7 tests) + `config.rs` XDG 이전·1회 마이그레이션 | `.migrated_v1` 삭제 + 구 파일 미삭제 |
| `M2` | `S7-2a`,`S7-2b` | `pgml::serialize::table` 승격(10 tests) + `table_editor` 위임화(기존 8 테스트 무수정 통과) | revert 안전(동작 무변경) |
| `M3` | `S7-2c` | `serialize_document`/`structural_eq` + 픽스처 왕복·멱등(24 tests) | 호출자 없는 신규 모듈 |
| `M4` | `S7-3a`,`S7-3b` | `pgml::format`(16 tests) + `handlers/format.rs`(6 tests) + 메뉴 항목 | 메뉴·핸들러만 revert |
| `M5` | `S7-4a`,`S7-4b` | `autosave.rs`(20 tests) + `startup.rs`(14 tests) | `main.rs` 훅 revert + 스냅샷 삭제 |
| `M5` | **`S7-4c`** | `AutosaveSchedule`(6 tests) + 핸들러 배선 + **강제 종료 회귀 5 tests** | 타이머 필드·배선 revert |
| `M6` | **`S7-5a`** | `settings-opened` Slint+Rust 배선 + prefs 재로드 + `TableEditMode::to_index/from_index`(2 tests) + **callback 감사표 §4** | 콜백 1개 revert |
| `M6` | **`S7-5b`** | 문서 동기화(`docs/API.md`·`docs/ARCHITECTURE.md`) + `i18n:S8` grep 실측 §5 + 본 회고 | 문서 커밋 revert |

---

## 3. `S7-4c` — 디바운스 재사용 스냅샷 스케줄

**계약 문구:** "편집 디바운스(150ms) 통과 후 **2초 idle** 에서 1회, 최소 간격 **5초** 스로틀".

| 구성 | 구현 | Why |
|---|---|---|
| 판정 | `AutosavePolicy::should_snapshot()` (S7-4a, 불변) | 시간 주입 순수 함수 — GUI 없이 불변식 고정 |
| 스케줄 | **신규** `AutosaveSchedule` — `note_edit`/`note_snapshot`/`reset` + `next_delay_ms(now, dirty)` | "언제 다시 tick 할지"까지 판정해야 재예약을 테스트할 수 있다 |
| 배선 | `EditorHandlers::arm_autosave()` ← **`run_deferred_refresh()`(디바운스 통과 지점)** + `apply_history_state()`(Undo/Redo 동기 경로) | 디바운스 게이트를 재사용 — 타이핑 중에는 150ms 타이머만 재시작된다 |
| 쓰기 | `write_snapshot(now)` → `AutosaveStore::write` 성공 시에만 `note_snapshot` | 실패를 성공으로 기록하면 5초 스로틀이 잘못 걸린다 |

### 발견된 설계 결함(착수 중) — 스로틀 재예약

첫 구현안은 "정책 위반 → 아무 것도 하지 않음"이었다. 그 경우 **두 번째 편집이 스로틀 구간에 들어가고 사용자가 그때 타이핑을 멈추면, 그 편집은 다음 편집이 올 때까지 스냅샷되지 않는다** — 강제 종료 시 마지막 편집이 소실된다. 따라서 `next_delay_ms` 는 스로틀 미달 시 `None`(타이머 해제)이 아니라 **남은 간격 `Some(ms)`** 를 돌려주어 재예약을 강제한다.

> **회귀 고정:** `throttled_second_edit_is_not_lost_before_kill` ([`autosave_forced_kill_test.rs`](../pgml_editor/tests/autosave_forced_kill_test.rs)) — 6.5초 tick 이 `Some(500)` 을 돌려주고 7초에 기록되며, 재시작 시 **두 번째 편집 내용**이 복구된다.

### 강제 종료 회귀 5건 (GUI 없이 재현)

| 테스트 | 고정하는 계약 |
|---|---|
| `forced_kill_after_idle_leaves_recoverable_snapshot` | idle 도달 → 기록 → 재시작 시 `inspect_recovery` 후보 + `Recovered` + `dirty` + 원본 경로 |
| `throttled_second_edit_is_not_lost_before_kill` | 스로틀 재예약(위 결함의 재발 방지) |
| `discard_on_prompt_deletes_snapshot_and_stops_reprompt` | 삭제 조건 ③ — 폐기 후 재프롬프트 금지 |
| `defer_keeps_snapshot_for_next_run` | 닫기·보류는 데이터를 지우지 않는다 |
| `save_success_before_kill_leaves_no_snapshot` | 삭제 조건 ① — 저장 성공 후 복구 프롬프트 금지 |

---

## 4. `S7-5a` — callback 배선 감사표 (실측)

**방법:** `editor.slint` 의 `MainWindow`(968행~) 선언 콜백 전량 vs `pgml_editor/src` 의 `ui.on_*` 등록 전량을 grep 으로 대조.

| # | MainWindow 콜백 | Rust 등록 | # | MainWindow 콜백 | Rust 등록 |
|:--:|---|:--:|:--:|---|:--:|
| 1 | `table-cell-edited` | ✅ | 17 | `new-clicked` | ✅ |
| 2 | `table-cell-edit-confirmed` | ✅ | 18 | `open-requested` | ✅ |
| 3 | `table-cell-tab-inserted` | ✅ | 19 | `save-as-requested` | ✅ |
| 4 | `table-delete-requested` | ✅ | 20 | `export-pdf-requested` | ✅ |
| 5 | `table-title-edited` | ✅ | 21 | `export-html-requested` | ✅ |
| 6 | `table-row-added` | ✅ | 22 | `export-markdown-requested` | ✅ |
| 7 | `table-col-added` | ✅ | 23 | `format-requested` | ✅ |
| 8 | `line-navigation-requested` | ✅ | 24 | `split-line` | ✅ |
| 9 | `table-edit-mode-changed` | ✅ | 25 | `merge-line` | ✅ |
| 10 | **`settings-opened`** | ✅ **(S7-5a 신규)** | 26 | `insert-tab` | ✅ |
| 11 | `line-edited` | ✅ | 27 | `outdent` | ✅ |
| 12 | `save-requested` | ✅ | 28 | `undo-requested` | ✅ |
| 13 | `bold-requested` | ✅ | 29 | `redo-requested` | ✅ |
| 14 | `italic-requested` | ✅ | 30 | `search-next-requested` | ✅ |
| 15 | `underline-requested` | ✅ | 31 | `search-replace-requested` | ✅ |
| 16 | `array-requested` | ✅ | 32 | `search-replace-all-requested` | ✅ |

**결과: 선언 32 / 등록 32 — 1:1, 미등록 0, 미선언 등록 0.**

- `Sidebar` 내부 `settings-opened` 는 컴포넌트 지역 콜백이며, `MainWindow` 인스턴스에서 `root.settings-opened()` 로 승격 배선했다(기존 `root-focus.focus()` 동작 유지).
- 창 닫기는 선언 콜백이 아니라 **`Window` 내장 `close-requested`** 이며 [`main.rs`](../pgml_editor/src/main.rs:75) 가 `on_close_requested` 로 배선한다(감사 대상 외, 기록 목적).
- `table-focused`·`table-cursor-changed`·`table-escape-requested`·`line-focused`·`line-changed` 는 **`EditorCanvas`/표 컴포넌트 지역 콜백**으로, `MainWindow` 계약에는 노출되지 않는다(감사 대상 외).

### 설정 재로드 배선

| 지점 | 동작 |
|---|---|
| Slint | Settings NavItem → `Sidebar.settings-opened` → `MainWindow.settings-opened` |
| Rust | `EditorHandlers::handle_settings_opened()` → `config::load_preferences()` → `ui.set_table_edit_mode(prefs.table_edit_mode.to_index())` |
| 매핑 단일화 | `TableEditMode::to_index/from_index` 가 시작 시퀀스(`main.rs`)·설정 화면 재로드·모드 변경 콜백의 **유일 구현** (이전에는 `main.rs` 지역 함수 + 핸들러 match 복제) |

---

## 5. `i18n:S8` 마커 실측 (grep 결과)

**명령:** `grep -rn "i18n:S8" --include=*.rs --include=*.slint .` → **마커 7줄**.
**대응 문자열: 14개** (계약 §2.6 예외 인벤토리 4항목과 일치, 범위 확장 0).

| 예외 # | 위치 | 문자열 수 | 내용 |
|:--:|---|:--:|---|
| 1 | [`editor.slint:1455`](../pgml_editor/ui/editor.slint:1455) | 1 | 메뉴 "Format Document" (기존 메뉴 라벨이 영어이므로 형식 통일) |
| 2 | [`main.rs:21-29`](../pgml_editor/src/main.rs:21) | 5 | 대화상자 제목 1 · 본문 1 · 버튼 3(`복구`/`폐기`/`나중에`) |
| 3 | [`startup.rs:36-42`](../pgml_editor/src/startup.rs:36) · [`startup.rs:266`](../pgml_editor/src/startup.rs:266) | 6 | 토스트 상수 5종 + 마이그레이션 실패 토스트 1 |
| 4 | [`handlers/format.rs:55`](../pgml_editor/src/handlers/format.rs:55) · [`handlers/format.rs:68`](../pgml_editor/src/handlers/format.rs:68) | 2 | "포맷: 변경된 내용이 없습니다" · "포맷 완료" |

> **정직 기록(범위 밖 관측):** [`startup.rs:43`](../pgml_editor/src/startup.rs:43) `NOTICE_START_FALLBACK` 은 한국어 신규 문자열이지만 **Sprint 1 T9 기존 문구 재사용**이므로 규칙 위반이 아니며 마커를 달지 않았다. S8-4 sweep 은 마커 목록이 아니라 **grep 결과 + 전량 문자열 조사**로 수행해야 이 항목이 누락되지 않는다.

---

## 6. 결함·교훈 (초록 게이트 뒤에 남은 것)

| # | 관측 | 원인 | 조치 |
|:--:|---|---|---|
| `F1` | 계약 §2.4 규칙 ②와 불변식 ①(`structural_eq`)이 문자 그대로 양립 불가 | 후행 공백이 AST 인라인 텍스트에 남는다 | `trailing_ws_insensitive_eq` 포맷 전용 프로젝션 + 계약 본체 불변 (ADR-S7 §2.4 부록, 사용자 A안) |
| `F2` | 헤딩 방출 시 접두 공백이 텍스트로 흡수 | 파서가 태그 뒤 공백을 보존 | 방출 규칙 정정(S7-2c) + `docs/API.md` 명문화 |
| `F3` | 인용 내부 목록은 왕복 불가(`"> - 항목"` → 인용 안 문단) | 파서가 인용 내용을 인라인으로만 취급 | 손실 목록 #5 등재 + 멱등성으로 대체 검증 |
| `F4` | 표 여는/닫는 태그 라인을 트리밍하면 구조가 바뀐다 | 태그 뒤 잔여 공백을 코드 본문/셀 내용으로 흡수 | 예외 구간 = 태그 라인 **포함** |
| `F5` | 스로틀 구간의 편집이 영영 스냅샷되지 않을 수 있었다 | "정책 위반 → 무동작" 구현 | `next_delay_ms` 가 남은 간격 반환 → 재예약 (§3) |
| `F6` | `Documents/` 부재로 과거 회고 링크 다수 해소 불가 | 문서 배치 규칙 미고정 | `D-S7-5=A` 로 `plans/`·`docs/` 고정, 본 문서를 대체 정본으로 선언 |

**교훈 3건(규칙 승격 후보):**

1. **"판정 + 지연"을 함께 돌려주는 API.** 순수 판정이 `bool` 이면 "지금 아니다"의 두 경우(영원히 아님 / 잠시 후 다시)를 구분할 수 없어 재예약이 누락된다. → 스케줄 판정은 `Option<u64>`(0/양수/없음) 형태로 설계한다.
2. **표면 근거 없는 완료 선언 금지 유지.** S7 의 모든 마감은 실행 출력 수치로만 기록했고, GUI 3항목은 완료로 선언하지 않았다(`F4`).
3. **계약 문구의 "양립 불가"는 실측으로 먼저 드러낸다.** `F1` 은 구현 착수 실측에서야 드러났다 — 계약 동결 시점에 "규칙 ↔ 불변식" 충돌 검사를 선행하면 해석 고정 비용이 줄어든다.

---

## 7. 승계·이관

| 항목 | 목적지 |
|---|:--:|
| Recent 패널·최근 문서 저장소(`S8-1`) · 사이드바 잔여 패널(`S8-2`) | Sprint 8 |
| i18n 코어 `tr()` + 로케일 JSON(`S8-3`) · 전량 치환 sweep(`S8-4`) · Slint 스모크(`S8-5`) | Sprint 8 |
| GUI 실동작 검증(복구 프롬프트·포맷 메뉴·설정 화면) | `S4-8` 수동 검증(사용자) |
| `S6F-B` 중첩 허용 블록 확장 | 원장 `[Carried]` 유지 |
| 파일 후행 개행 규칙 확정(Sprint 1 T6 잔여) | 별도 결정 |
| `pgml-pdf-004` 내장 압축 CJK 폰트 | 원장 `[Carried]` |

**Sprint 8 진입 조건 충족:** ① XDG 설정 경로(`Preferences.language` 추가 위치) 확보 ② 시작 시퀀스 6단계 분해 완료 — **로케일 로드 삽입 지점 = `load_configuration` 직후 1곳** ③ `settings-opened` 배선으로 설정 화면 표면 확정.
