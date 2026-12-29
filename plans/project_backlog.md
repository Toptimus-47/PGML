# 프로젝트 백로그 원장 (Persistent Ledger)

> **역할 분리 — 이 문서의 존재 이유**
>
> | 계층 | 파일 | 쓰기 규칙 | 완료 시 |
> |---|---|---|---|
> | 실행 보드 | [`kanban.md`](../kanban.md) | 착수 1건만 `[In Progress]` (WIP=1) | **행 삭제** (Vaporization — 컨텍스트 절감) |
> | 영속 원장 | 본 문서 | 상태 전이를 **갱신·추가**만 | **삭제 금지** (이력 보존) |
> | 계약/경계 SSOT | [`plans/sprint6_decision_record.md`](sprint6_decision_record.md) · [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md) | 개정 이력 | 삭제 금지 |
>
> **중복 SSOT 회피:** 본 문서는 **상태 추적만** 담당한다. 계약·불변식·시그니처는 스프린트 결정 기록이 정본이며, 실행 절차는 [`plans/sprint6_execution_plan.md`](sprint6_execution_plan.md) 를 링크로 대체한다(내용 복사 금지).
>
> **상태 표기:** `[To Do]` `[In Progress]` `[Done]` `[Blocked]` `[Carried]`

---

## Sprint 6 — 문법 확장 + 불변식 고정 ✅ 종료

> **마감 요약 (실행 출력 기준)**
> - 게이트: `cargo build --workspace` 성공 · `cargo test --workspace` **209 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0**
> - 테스트 증가: 착수 전 191 → 종료 209 (**+18**: lexer 4 · parser 7 · 중첩 회귀 7)
> - 계약 대응: §2.1(파서 불변식·깊이 상한) · §2.2(raw 1:1·평탄화 순서·자식 폐기 금지) · F1(`escape_html`) · F2(실제 픽스처 3종)
> - **미검증:** GUI 시각 확인(중첩 들여쓰기 16px 렌더) — 사용자 수동 검증 대상(`F4`/`S4-8` 승계)
> - 이월: 아래 `[Carried]` 표(S7·S8·`S4-8`·`pgml-pdf-004`)
>
> 계약: [`plans/sprint6_decision_record.md`](sprint6_decision_record.md) · 경계: [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md) §3 · 실행: [`plans/sprint6_execution_plan.md`](sprint6_execution_plan.md) §3~§4

| ID | 계약 단위 항목 | 상태 | 게이트 | 실행 스텝(링크로 대체) | 완료 기록 |
|:--:|---|:--:|---|:--|---|
| `S6-1` | ADR-S6 동결 + 명세 §1.4·§1.5 중첩 규칙 신설 + `D4`/`D5`·`D8=B` 계약 선언 | `[Done]` | `cargo build --workspace` | 실행 계획 §4 `S6-1` | `cargo build --workspace` 성공(경고 0). 명세 §1.4·§1.5.1~§1.5.6 신설, 결정 기록 §6 구현 세부 부록 추가 |
| `S6-2` | lexer 들여쓰기 → `Token::{UnorderedList, OrderedList, BlockQuote}{indent}` + `parse_list`/`parse_blockquote` 재귀화 | `[Done]` | `cargo test --workspace` | 실행 계획 §4 `S6-2` (스텝 2a~2d) | `cargo test --workspace` 202 passed / 0 failed. 신규 11건(lexer 4 · parser 7), `MAX_NEST_DEPTH=8` 클램프·탭 우선·혼합 분리 검증 |
| `S6-3` | 렌더 DFS 평탄화 + `ProcessedLine.indent_level` + Slint `indent-level` 전파 5지점 | `[Done]` | `cargo test --workspace` | 실행 계획 §4 `S6-3` (스텝 3a~3d) | `cargo build`/`test` 통과. `list_raw_line_count` 재귀화(자식 점유 줄 포함), list DFS 평탄화(본문=첫 Paragraph 한정), quote `depth+1`, `Theme.indent-step=16px` 전파 |
| `S6-4` | 실제 PGML 픽스처 확대(`R24`/`F2`) + 평탄화 순서 회귀 + `escape_html` 정책 명문화(`R14`/`F1`) | `[Done]` | 전체 게이트(경고 0) | 실행 계획 §4 `S6-4` (스텝 4a~4c) | 전체 게이트 통과(209 passed, clippy 0). 픽스처 3종(`sample_nested_list/quote/mixed`) + `nested_invariant_test` 7건 + `docs/API.md` escape 정책 절 신설 |

**완료 기록 규칙:** 각 행을 `[Done]` 으로 바꿀 때 `완료 기록` 칸에 **게이트 결과 1줄**(예: `test 176 pass / clippy 0`)을 남긴다. 수치는 추정하지 않고 실행 출력만 기록한다.

---

## Sprint 6F — 중첩 문법 실사용 보완 ✅ 종료

> **마감 요약 (실행 출력 기준)**
> - 게이트: `cargo build --workspace` 성공 · `cargo test --workspace` **225 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0**
> - 테스트 증가: 209 → 225 (**+16**: indent_ops 9 · 래핑 예산 3 · F11 1 · F1/F2·F3 픽스처 3)
> - 계약: [`plans/sprint6_followup_decision_record.md`](sprint6_followup_decision_record.md) — `S6F D1=A D2=A D3=A D4=B D5=A D6=B`
> - **회고:** `Documents/Sprint6_Retrospective.md` (**로컬 전용 · 저장소 미수록**) — 원인 분석 P1~P7 + 규칙 승격 R-A~R-F. 커밋본 회고 정본은 [`plans/sprint7_retrospective.md`](sprint7_retrospective.md)·[`plans/sprint8_retrospective.md`](sprint8_retrospective.md)
> - **미검증:** 16px 시각 렌더·표식 복구의 실제 화면 확인(사용자 수동, `S4-8` 승계) · F4 px 오버플로 크기(폰트 의존)
> - 이월: `S6F-6`(D1=B) **미발생** — 설계는 계획서 §9 보존

| ID | 계약 단위 항목 | 상태 | 게이트 | 완료 기록 |
|:--:|---|:--:|---|---|
| `S6F-0` | 실측 프로브 — F1·F4·F7·F8·F11 재현/반증 | `[Done]` | 프로브 실행 | `.local_data/s6f_probe` 출력으로 5건 확정, F4 px 크기만 미검증. 수치는 계획서 §7 |
| `S6F-1` | ADR-S6F + 명세 §1.5.3·§1.5.4·§1.5.7·§1.5.8 + S5 §2.2-8 | `[Done]` | `cargo build --workspace` | 성공(경고 0) |
| `S6F-2` | Slint 분기 우선순위(목록≻인용) + indent 전파(F1·F2·F3) | `[Done]` | `cargo test --workspace` | 통과 |
| `S6F-3` | 래핑 예산(F4) + 코드 점유 줄 수(F11) | `[Done]` | `cargo test --workspace` | F11 실패 테스트 선작성 → 수정 → 통과 |
| `S6F-4` | 편집 동작(F7·F8·F9·F10) + `indent_ops` 단위 9건 | `[Done]` | `cargo test --workspace` | 통과 |
| `S6F-5` | 픽스처 2종 + 회귀 확장 + 전체 게이트 + 마감 | `[Done]` | 전체 게이트 | **225 passed / clippy 0** |

---

## 승계·이관 대기 (`[Carried]` — 원장 상주 항목)

| ID | 항목 | 목적지 | 출처 | 상태 |
|:--:|---|:--:|---|:--:|
| `S7-1` | 경로 모듈 + XDG 이전(`D7=B`) + 구 경로 마이그레이션 | Sprint 7 | 분할 계획 §4 | `[Done]` (M1) |
| `S7-2` | `pgml::serializer` 승격(`D4=A`) + 표 규칙 코어 이동 + 왕복 테스트 | Sprint 7 | 분할 계획 §4 | `[Done]` (M2·M3) |
| `S7-3` | 포맷 명령(`D5=A` 보수적 정규화) — `S7-3a` 코어 + `S7-3b` 배선 | Sprint 7 | 분할 계획 §4 | `[Done]` (M4) |
| `S7-4` | 자동 저장·복구(`D9=A`) — `S7-4a`/`S7-4b`/`S7-4c` | Sprint 7 | 분할 계획 §4 | `[Done]` (M5) |
| `S7-5` | `settings-opened` Rust 배선 + 메뉴 잔여(`R8` 부분) | Sprint 7 | 분할 계획 §4 | `[Done]` (M6) |
| `S8-1` | 최근 문서 저장소(`D6=A`) + Recent 패널(`R7`) | Sprint 8 | 분할 계획 §5 | `[Done]` — 344 passed / clippy 0 |
| `S8-2` | 사이드바 잔여 패널(Explorer/Guide/Cloud) | Sprint 8 | 분할 계획 §5 | `[Done]` — 346 passed / clippy 0 |
| `S8-3` | i18n 코어(`D8=B`) — `tr()` + 로케일 JSON + `Strings` 주입 | Sprint 8 | 분할 계획 §5 | `[Done]` — 359 passed / clippy 0 |
| `S8-4` | 전량 치환 sweep + 잔존 영어 검사 | Sprint 8 | 분할 계획 §5 | `[Done]` |
| `S8-5` | Slint 최소 스모크(`D10=A`) | Sprint 8 | 분할 계획 §5 | `[Done]` |
| `S6F-B` | 중첩 허용 블록 확장(`D1=B`) — **설계 보존·구현 보류**(사용자 지시). lexer 토큰 `indent` 확장 + `parse_nested_child` 4분기 확장. 착수 조건: `S6F-2`·`S6F-3` 완료 + `F11` 해소 + `S7-2` 계약 반영 + 사용자 승인 | S7 이후 후보 | [`plans/sprint6_followup_plan.md`](sprint6_followup_plan.md) §9 | `[Carried]` |
| `pgml-refactor-5-3` | lexer 모듈 분리 — 1099줄 `lexer/mod.rs` → `lexer/{mod,table,code,list,inline,tests}.rs`. 공개 표면·외부 import 경로 불변, 표 태그 판정 술어 공용화(N2 재발 경로 1건 제거) | 리팩터링 백로그 | [`plans/phase5_tasks_2_to_5_plan.md`](phase5_tasks_2_to_5_plan.md) Task 5-3 | `[Done]` — 게이트 **397 passed / 0 failed · build·clippy 경고 0**(기준선 동일). `fmt --check` 는 착수 전부터 실패 상태 |
| `S4-8` | GUI 수동 검증(항목 수치는 대장 집계 인용) — **완료 선언은 사용자만 가능**(`F4`) | 사용자 수행 | Sprint 4 결정 기록 | `[Carried]` — 대장 SSOT 는 [`plans/manual_verification_ledger.json`](manual_verification_ledger.json)(항목·결손 수치는 **집계를 인용**하고 하드코딩하지 않는다). Sprint 9 Track A `S9A-3` 으로 `TS` 스위트 미매핑분 복원 완료(`gaps` 0) · `S9A-8` 완료 선언 스냅샷 [`plans/manual_verification_result.md`](manual_verification_result.md) 신설 · `S9A-9` 항목 수치 하드코딩 제거(대장 집계 인용으로 통일, `ad9788e`) |

> **정합성 정정 기록 (2026-12-10, A1):** 승계 표의 `S8-1`~`S8-3` 이 `[Carried]` 로 남아 있었으나 Sprint 8 절은 이미 `[Done]` 이었다 — **원장 내부 불일치**였으므로 Sprint 8 완료 기록의 게이트 수치를 인용해 `[Done]` 으로 정정했다(수치 출처: 아래 Sprint 8 표 `S8-1`/`S8-2`/`S8-3` 행). 원장 운영 규칙 2("보드에서 행이 사라진 시점에 `[Done]`")를 사후 준수한 것이다.
| `pgml-pdf-004` | 내장 압축 CJK 폰트 폴백 + 라이선스 고지 | Sprint 3 잔여 | [`kanban.md`](../kanban.md) 백로그 | `[Done]` — 게이트 **381 passed / 0 failed · build·clippy 경고 0** · 신규 6건(`pdf_renderer`) + 5 i18n 키 |

---

## Sprint 7 — 문서·설정 I/O 계층 ✅ 종료 · 보드 카드 0

> **마감 요약 (실행 출력 기준)**
> - 게이트: `cargo build --workspace` 성공 · `cargo test --workspace` **334 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0**
> - 테스트 증가: 225 → 334 (**+109**). 마일스톤별 누적: M1 238 → M2 248 → M3 262 → M4 287 → M5(`S7-4b`) 321 → M5(`S7-4c`)+M6 334
> - 계약 대응: §2.1 구조 왕복 · §2.3 XDG/`.local_data` 경계 · §2.4 허용 4규칙 + 예외 2구간 · §2.5 자동 저장·복구(삭제 조건 3종) · §2.6 문자열 예외 4항목
> - **미검증:** GUI 실동작 3항목(복구 프롬프트 실표시·포맷 메뉴 동작·설정 화면 값 표시) — `S4-8` 수동 검증 승계(`F4`, 완료 선언은 사용자만)
> - **회고:** [`plans/sprint7_retrospective.md`](sprint7_retrospective.md) — callback 감사표(선언 32/등록 32) · `i18n:S8` grep 실측(마커 7줄/문자열 14개) · 결함 6건(F1~F6) · 교훈 3건
> - 이월: `S8-1`~`S8-5`(Sprint 8) · `S4-8` · `S6F-B` · `pgml-pdf-004` · 파일 후행 개행 규칙(별도 결정)
>
> **계약 SSOT:** [`plans/sprint7_decision_record.md`](sprint7_decision_record.md) — `Sprint7 D-S7-1=A D-S7-2=A D-S7-3=A D-S7-4=A D-S7-5=A` (사용자 승인)
> **경계:** [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md) §4 · **선행:** Sprint 6 / S6F 종료(225 passed, 경고 0)
> **롤백 원칙:** 아래 마일스톤은 **독립 커밋 경계**이며, 되돌리기는 해당 커밋 revert 만으로 성립해야 한다(결정 기록 §3).
> **WIP = 1:** 한 번에 한 마일스톤만 `[In Progress]`, 완료 시 보드 행 삭제 후 본 원장만 `[Done]` 으로 전이.

| ID | 마일스톤 | 계약 단위 항목 | 상태 | 게이트 |
|:--:|:--:|---|:--:|---|
| `S7-0` | `M0` | ADR-S7 동결 — 직렬화 왕복 정의(구조 왕복) · XDG/`.local_data` 경계 · 문자열 예외 인벤토리 · 포맷 정규화 집합 · 문서 배치 | `[Done]` | 문서 링크 점검 + 보드 시드 |
| `S7-1a` | `M1` | `paths.rs` — XDG/HOME/오버라이드 주입식 순수 리졸버 + 단위 테스트 | `[Done]` | `cargo test -p pgml_editor --lib paths` → **7 passed**. `PgmlPaths::resolve` 는 환경 조회 주입식(부수효과 0), 오버라이드·XDG·HOME 파생·`.local_data` 폴백 4단계 우선순위 고정 |
| `S7-1b` | `M1` | `config.rs` 개정 — prefs XDG 이전, 구 경로 1회 마이그레이션(마커·폴백·구 파일 미삭제) | `[Done]` | 전체 게이트 **238 passed / clippy 경고 0**(`pgml` 82 · `pgml_editor` 125 · 통합 10 · italic 3 · mock 3 · nested 11 · wrap 4). 신규 13건(paths 7 + config 6). 실패 우선 테스트로 "신 경로 정본 시 마커 미생성" 규칙을 설계에 맞춰 정정 |
| `S7-2a` | `M2` | 표 직렬화 규칙 코어 승격 — `TableNotation`·`escape_cell`·구분자 오류 타입화·탭 조인 | `[Done]` | `cargo test -p pgml serialize` → **10 passed**. `SerializeError::CellContainsDelimiter{row,col,kind}` 타입화, 별칭·구분자·빈 셀·빈 행·이스케이프 규칙 고정. `Display` 는 기술 영문(사용자 문구는 표면 책임) |
| `S7-2b` | `M2` | `try_to_pgml_markup` 위임화 + 규칙 중복 삭제 — **기존 표 테스트 무수정 통과** | `[Done]` | 전체 게이트 **248 passed / clippy 경고 0**(pgml 92 · pgml_editor 125 · 통합 10 · italic 3 · mock 3 · nested 11 · wrap 4). `escape_cell`·`open_tag` 중복 삭제, 별칭 판정은 `TableTag::from_open_tag` 로 단일화, `table_editor` 8 테스트 **무수정 통과** |
| `S7-2c` | `M3` | `serialize_document` 정본 표기 생성기 + `structural_eq` 프로젝션 + 픽스처 구조 왕복·멱등성 테스트 | `[Done]` | 전체 게이트 **262 passed / clippy 경고 0**(pgml 106 · pgml_editor 125 · 통합 10 · italic 3 · mock 3 · nested 11 · wrap 4). `serialize` 24건. 실측으로 계약 3건 정정 — ① 헤딩 접두 공백 금지(파서가 태그 뒤 공백을 텍스트로 보존) ② 인용 중첩은 들여쓰기+단일 `>` ③ **인용 내부 목록은 왕복 불가**(`"> - 항목"` → 인용 안 문단) → 손실 항목 등재 + 멱등성으로 대체 검증. 손실 목록 5종을 [`docs/API.md`](../docs/API.md) 에 명문화 |
| `S7-3a` | `M4` | 포맷 정규화 코어 — 허용 4규칙, 코드/표 예외, `parse∘format` 구조 항등 + 멱등 테스트 | `[Done]` | 전체 게이트 **281 passed / clippy 경고 0**(pgml 122 · pgml_editor 125 · format_invariant 3 · 통합 10 · italic 3 · mock 3 · nested 11 · wrap 4). `format` 16건 + 불변식 3건. 실측으로 계약 **2건 해석 고정**(ADR-S7 §2.4 부록) — ① 구조 항등은 `structural_eq` 가 아니라 `trailing_ws_insensitive_eq`(후행 공백 무시 프로젝션) ② 예외 구간은 **여는/닫는 태그 라인 포함**. `normalize_newlines` 를 코어로 승격하고 에디터는 위임(동작 무변경, 기존 테스트 무수정 통과). 스트레스 픽스처 `sample_format_stress.pgml` 신규 |
| `S7-3b` | `M4` | 포맷 명령 배선 — 핸들러 + Undo 1스텝 + 메뉴 항목(`// i18n:S8`) + 오버레이 높이 | `[Done]` | 전체 게이트 **287 passed / clippy 경고 0**(pgml 122 · pgml_editor 131 · format_invariant 3 · 통합 10 · italic 3 · mock 3 · nested 11 · wrap 4). 신규 6건(`handlers::format`). 신설 [`handlers/format.rs`](../pgml_editor/src/handlers/format.rs) — `format_lines()` 순수 판정(`Unchanged`/`Changed`)으로 "변경 없음" 시 Undo 스텝·dirty 미승격, 변경 시 `push_history(None)`(라인 병합 금지 = 문서 전체 1스텝). 메뉴 "Format Document"(`// i18n:S8`, §2.6 예외 #1) + 토스트 2종(§2.6 예외 #4). 오버레이 높이 190px → **278px**(항목 8개 실측: 32×8 + 간격 2×7 + 패딩 4×2) |
| `S7-4a` | `M5` | `AutosavePolicy` 순수 판정 + 스냅샷 쓰기·읽기·삭제(테스트 경로 격리) | `[Done]` | 전체 게이트 **307 passed / clippy 경고 0**(pgml 122 · pgml_editor 151 · format_invariant 3 · 통합 10 · italic 3 · mock 3 · nested 11 · wrap 4). 신규 20건(`autosave` 18 + `fs_atomic` 2). 신설 [`autosave.rs`](../pgml_editor/src/autosave.rs) — `AutosavePolicy { idle_ms 2000, min_interval_ms 5000 }` + `should_snapshot(now, last_edit_at, last_snapshot_at, dirty)` 순수 판정(시계 역행은 `saturating_sub` 로 **기록 안 함** = 안전측), `AutosaveStore` 가 본문 `session.pgml`·메타 `session.json` **쓰기(본문→메타 순서 고정)**·읽기(메타 손상/부재 시 본문만 복구 + `meta_intact=false`)·삭제(멱등) 담당. 경로 조립은 `PgmlPaths` 위임, 테스트는 `.local_data/s7_tests/` 격리. 시작 시퀀스·복구 프롬프트·디바운스 스케줄은 `S7-4b`/`S7-4c` 소관(미착수). 원자적 쓰기 소비자가 3번째가 되어 `fs_atomic` 로 **단일화** — `config::write_atomic`·`handlers::file::atomic_write` 는 위임만 남김(동작 무변경, 기존 테스트 무수정 통과) |
| `S7-4b` | `M5` | 시작 시퀀스 4함수 분해 + 복구/폐기 프롬프트 + 삭제 조건 3종 | `[Done]` | 전체 게이트 **321 passed / clippy 경고 0**(pgml 122 · pgml_editor 165 · format_invariant 3 · 통합 10 · italic 3 · mock 3 · nested 11 · wrap 4). 신규 14건(`startup` 12 + `autosave` 2). 신설 [`startup.rs`](../pgml_editor/src/startup.rs) — 시작 시퀀스 ①~⑥을 단계 함수로 분해(`resolve_paths` → `load_configuration` → `inspect_recovery` → `resolve_recovery` → `decide_document` → `apply_document_state`). **S8 삽입 지점 고정:** 로케일 로드는 `load_configuration` **직후** 1곳(R4 완화). 프롬프트는 `RecoveryPrompt` 트레이트 **주입** — rfd 대화상자는 `main.rs` 소유이므로 복구/폐기/보류 3분기가 GUI 없이 검증된다. 삭제 조건 3종은 `SnapshotDeleteTrigger`(① `SaveSucceeded` ② `NewDocument` ③ `DiscardRecovery`)로 열거하고 `delete_snapshot_on()` 단일 수렴(테스트가 3트리거 수렴·멱등 고정). 복구 시 `is_dirty = true`(저장 유도)·`document_path` 만 복원하고 **파일 쓰기 없음**. 대화상자 닫기(X)·취소는 **보류**(스냅샷 보존) — 실수 1회로 복구 자산이 사라지지 않게 폐기를 명시 선택에만 묶었다. 신규 문자열은 §2.6 예외 #2·#3 에 한정하고 `// i18n:S8` 부착. `EditorHandlers::with_autosave()` 로 시작 시퀀스가 해석한 저장소를 주입(경로 이원화 방지) |
| `S7-4c` | `M5` | 디바운스 재사용 스냅샷 스케줄 + 강제 종료 시나리오 회귀 | `[Done]` | 전체 게이트 **334 passed / clippy 0**(pgml 122 · pgml_editor 173 · forced_kill 5 · format_invariant 3 · 통합 10 · italic 3 · mock 3 · nested 11 · wrap 4). 신규 11건(autosave `AutosaveSchedule` 6 + `autosave_forced_kill_test` 5). `AutosaveSchedule` 는 시각만 보관하고 `next_delay_ms(now, dirty) -> Option<u64>`(0=기록 / ms=재예약 / 없음=타이머 해제)로 **대기 시간까지 판정** — 타이머는 핸들러 소유. 배선: `run_deferred_refresh()`(디바운스 통과) + `apply_history_state()`(Undo/Redo 동기 경로)가 `arm_autosave()`, `sync_document()` 가 `note_edit()`, 문서 교체 3지점(시작·신규·열기)이 `reset_autosave_schedule()`. **설계 결함 F5 발견·수정:** 스로틀 미달 시 `None`(타이머 해제)이면 그 편집이 영영 스냅샷되지 않는다 → 남은 간격 반환으로 재예약 강제, 회귀로 고정 |
| `S7-5a` | `M6` | `settings-opened` Rust 배선 + 설정 진입 시 prefs 재로드 + Slint callback 대비 배선 감사표 | `[Done]` | 전체 게이트 **334 passed / clippy 0**(위와 동일 실행). 신규 2건(config 인덱스 매핑). Slint: `MainWindow.callback settings-opened()` 신설 + `Sidebar` 인스턴스에서 `root-focus.focus()` 유지한 채 `root.settings-opened()` 승격. Rust: `handle_settings_opened()` → `config::load_preferences()` 재로드 → `set_table_edit_mode(prefs.table_edit_mode.to_index())`. 매핑 중복 제거 — `TableEditMode::to_index/from_index` 단일 구현(이전: `main.rs` 지역 함수 + 핸들러 match 복제). **감사표 실측: 선언 32 / 등록 32 (1:1, 미등록 0)** — [`sprint7_retrospective.md`](sprint7_retrospective.md) §4 |
| `S7-5b` | `M6` | 마감 — 게이트 전구간, `docs/` 동기화(직렬화 규칙·표기 손실 목록·포맷 계약), `i18n:S8` grep 실측, 회고 | `[Done]` | 전체 게이트 **334 passed / clippy 0**. `docs/API.md` — 경로 계층·설정·자동 저장·복구 절 신설(`PgmlPaths`·`PrefsLoad`/`MigrationOutcome`·`AutosavePolicy`/`Schedule`/`Store`·`SnapshotDeleteTrigger`·시작 시퀀스 ①~⑥·S8 로케일 삽입 지점). `docs/ARCHITECTURE.md` — 크레이트 레이아웃에 `paths`·`config`·`fs_atomic`·`autosave`·`startup`·`serialize/`·`format` 반영 + I/O 계층 의존 다이어그램. `i18n:S8` grep 실측 — **마커 7줄 / 문자열 14개**(예외 #1 1 · #2 5 · #3 6 · #4 2), 범위 확장 0. 회고 [`plans/sprint7_retrospective.md`](sprint7_retrospective.md)(`Documents/` 부재 유지 — `D-S7-5=A` 에 따라 `plans/` 배치) |

**미검증 예고:** GUI 실동작(복구 프롬프트·포맷 메뉴·설정 화면)은 `S4-8` 수동 검증으로 승계한다 — 완료 선언은 사용자만 가능(`F4`).

---

## Sprint 8 — UI 표면 완성 · 언어 정책 · UI 게이트 `[Done]`

> **계약 SSOT:** [`plans/sprint8_decision_record.md`](sprint8_decision_record.md) — `Sprint8 D-S8-1=A D-S8-2=A D-S8-3=A D-S8-4=A D-S8-5=A` (권고 기본값, 착수 시 사용자 확정)
> **경계:** [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md) §5 · **선행:** Sprint 7 종료(334 passed, 경고 0)
> **S7 이 제공한 진입 조건:** ① XDG 설정 경로(`Preferences.language` 추가 위치) ② 시작 시퀀스 6단계 — **로케일 로드 삽입 지점 = `load_configuration` 직후 1곳** ③ `settings-opened` 배선으로 설정 표면 확정
> **WIP = 1:** 아래에서 `[In Progress]` 는 항상 1건. 완료 시 보드 행 삭제 + 본 원장 `[Done]`.
> **문자열 규칙 해제 조건:** `S8-4` sweep 이 끝나면 신규 사용자향 문자열은 **로케일 테이블 경유**가 유일 경로다(하드코딩 금지, 잔존 영문 검사로 강제).

> **마감 요약 (실행 출력 기준)**
> - 게이트: `cargo build --workspace` 성공 · `cargo test --workspace` **375 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0**
> - 테스트 증가: 334 → 375 (**+41**). 누적: `S8-1` 344 → `S8-2` 346 → `S8-3` 359 → `S8-4` 371 → `S8-5`/`S8-6` 375
> - 카탈로그: **89 키** (`SLINT_KEYS` 58 · `RUST_ONLY_KEYS` 31) — ko/en 1:1, `Strings` 필드 58
> - **미검증:** GUI 실동작 3항목(로케일 전환 실표시 · Recent 클릭 열기 · 패널 표시) — `S4-8` 수동 검증 승계(완료 선언은 사용자만, `F4`)
> - **회고:** [`plans/sprint8_retrospective.md`](sprint8_retrospective.md) — 결함 `F1`~`F6` · 규칙 승격 `R-A`~`R-G`
> - 이월: `S4-8`(수동) · `S6F-B` · `pgml-pdf-004`(차기 1순위)

| ID | 마일스톤 | 계약 단위 항목 | 상태 | 게이트 |
|:--:|:--:|---|:--:|---|
| `S8-0` | `N0` | ADR-S8 동결(문자열 단일 테이블·최근 문서 저장 위치·패널 범위) + 보드 시드 | `[Done]` | 문서 링크 점검 — ① 사용자 승인으로 `D-S8-1`~`D-S8-5` **전부 A 동결**(ADR §1 상단에 동결 사실 기록) ② 링크 실측 정정: `editor.slint:526`(HorizontalLayout) → **`:492`**(Sidebar 컴포넌트 선언), `main.rs:12`(주석) → **`startup.rs:153`**(`load_configuration` = 로케일 삽입 지점). `paths.rs:22/26/76`·`types.slint:4`·분할계획 `:101` 은 유효 ③ 보드 시드: `.ai/kanban.md` 신규(직전 파일은 빈 상태 · **로컬 전용 · 저장소 미수록**) — `S8-1` 만 `[In Progress]`(WIP=1) |
| `S8-1` | `N1` | 최근 문서 저장소(`D6=A`) + Recent 패널 — `recent.rs`(최대 개수·중복 제거·실패 무시) + 열기/저장 시 기록 + 클릭 열기 | `[Done]` | 전체 게이트 **344 passed / 0 failed · clippy 경고 0 · build 경고 0**(S7 종료 334 → **+10**). 신규 10건: `recent` 7(기록·중복 병합·상한 10·파일 부재·깨진 JSON·정렬+상한 재강제·`clear` 멱등) + `paths` 1(`recent_path` 오버라이드) + `editor_adapter` 2(파일명 파생·빈 모델). 구현: `PgmlPaths::recent_path()`(`cache_dir/recent.json`, 문자열 조립 0) · `RecentStore::{load,record,clear}`(`fs_atomic::write_atomic` 재사용) · `EditorHandlers::with_stores()` 신설(`with_autosave` 는 위임 유지) · `open_document_from()` 로 열기 경로 단일화(파일 대화상자·Recent 클릭 공유) · `recent-activated` 콜백 배선. 패널은 **사이드바 내부**에 배치(본문 영역을 덮으면 편집 불가) — 목록 0건이면 빈 상태 문구. `editor.slint` Slint 경고(padding on Text) 3건 실측 후 제거 |
| `S8-2` | `N2` | 사이드바 잔여 패널(Explorer/Guide/Cloud) 최소 구현 — 빈 Placeholder 제거 | `[Done]` | 전체 게이트 **346 passed / 0 failed · clippy 경고 0 · build 경고 0**(S8-1 344 → **+2**). 신규 2건: `document_path_label` (전체 경로 / "저장되지 않음"). 구현: **Explorer** = 표시명 + 전체 경로 + `total-lines` + 수정 여부(수정됨/저장됨) + "다른 파일 열기"(기존 `open-requested` 승격 — 콜백 신설 0) · **Guide** = PGML 문법 정적 요약 8줄(`LANGUAGE_SPEC.md` §1 실측 기준: `[H1]~[H6]`·목록·`>`인용·`[TL(제목)]`·`[CD]`·`[B]/[I]/[U]`·`[HL]`·`[fn]`) · **Cloud** = "미구현" 배지 + 사유 문구(가짜 동기화 동작 0, `R5`). 패널 데이터는 `refresh_explorer_ui()` 1곳에서 배포(생성·`sync_document`·`apply_startup_state`·저장 성공 2곳). Slint 실측 정정 1건: `Sidebar` 에 `file-name` 속성 부재 → 컴파일 오류 확인 후 주입 |
| `S8-3` | `N3` | i18n 코어(`D8=B`) — `tr()` + 로케일 JSON(`ko`/`en`) + `Strings` 구조체 + `Preferences.language` + 로딩 실패 폴백 | `[Done]` | 전체 게이트 **359 passed / 0 failed · clippy 경고 0 · build 경고 0**(S8-2 346 → **+13**: i18n 9 · catalog 3 · config 1). 구현: `i18n/mod.rs`(`Locale`·`parse_catalog`·`embedded`·`lookup` 3단 폴백·`tr()`·`load_strings`/`load_strings_in`) · `i18n/catalog.rs`(`KEYS` 20개 정본 + `build()`) · `assets/locales/{ko,en}.json`(20키 1:1) · `types.slint` `Strings`(20필드) + `MainWindow.in-out property <Strings> strings`(ko 기본값 완전 초기화) · `Preferences.language`(`#[serde(default)]`, 기본 `Ko`). 폴백 위치 = [`startup.rs`](../pgml_editor/src/startup.rs:255) `load_configuration()` **직후 1곳**(`S7-4b` 가 남긴 지점). 검사 고정 4종: ko/en 키 집합 동일 · 빈 값 0 · ko 한글 존재/en 한글 0 · `KEYS`↔JSON 양방향 일치. 이미 바인딩한 표면: 사이드바 nav 5종·WORKSPACE·Explorer(제목/줄/수정여부/열기)·Guide 제목·Recent(제목/빈 상태)·Cloud(제목/사유)·설정 화면 제목·표 편집 모드 — 나머지 문자열은 `S8-4` sweep 대상 |
| `S8-4` | `N4` | 전량 치환 sweep — 사이드바·설정·메뉴·다이얼로그·툴팁 → `strings.*`, **잔존 영문 검사** 통과 | `[Done]` | 전체 게이트 **371 passed / 0 failed · clippy 경고 0**(S8-3 359 → **+12**). 신규 4건: `i18n` 2(`tr_fmt` 치환·인자 누락 시 `{name}` 보존) + `catalog` 2(계층 분할·필드 매핑 비어있지 않음). 카탈로그 **89 키**: `SLINT_KEYS` 58 · `RUST_ONLY_KEYS` 31. 구현: `i18n::{tr_fmt, lookup_fmt}`(문구 전체를 카탈로그가 소유, 호출부는 `{이름}` 인자만 — 어순 차이 흡수) · `EditorHandlers.locale` + `set_locale`/`tr`/`tr_fmt`(Rust 토스트·rfd 대화상자 문구의 로케일 정본) · `export_document() → ExportError{Parse,Render}`(로케일 중립, 문구는 핸들러가 조립 — `R-C`) · `startup`: `NOTICE_*` 문구 상수를 **키 상수**로 전환하고 `RecoveryPrompt::ask(snapshot, locale)`·`origin_label(snapshot, locale)`·`resolve_recovery(.., locale)` 로 로케일 관통 · `handle_settings_opened` 가 `strings` 재주입 + `set_locale`. 표면: `SearchBar`/`TopBar`/`StatusBar`/`EditorCanvas` 에 `Strings` 주입, 검색·툴바·안내·메뉴 8종·대화상자·설정 화면·상태바 접두어 전량 바인딩. 가짜 초기 토스트(`Formatting saved` + `show-toast: true`) 제거 → `false`/`""`(`R-G`). **강제:** 신설 [`i18n_sweep_test.rs`](../pgml_editor/tests/i18n_sweep_test.rs) 6건이 `.slint` 3파일 원문을 스캔해 하드코딩 라벨 0·툴팁 바인딩·대화상자 리터럴 대입 금지·창 제목 유일성을 고정. 결함 `F1`~`F6` → 규칙 `R-A`~`R-G`([회고](sprint8_retrospective.md)) |
| `S8-5` | `N5` | Slint 최소 스모크(`D10=A`) — 미리보기/네비게이션 표면 회귀 + 불변식 재확인 | `[Done]` | 전체 게이트 **375 passed / 0 failed · clippy 경고 0**(S8-4 371 → **+4**). 신설 [`slint_smoke_test.rs`](../pgml_editor/tests/slint_smoke_test.rs) 4건: ① `MainWindow` callback **선언 33 ↔ `ui.on_*` 등록 33 (1:1, 양방향 diff 0)** ② `document_to_line_model()` 행 수 = 원문 라인 수 + 행별 `raw-text` 보존 ③ 빈 문서 = 0행 ④ 짧은 쪽에서 패닉 없음. `i18n_sweep_test` 가 `Strings` **필드 58 = `SLINT_KEYS` 58** · `ko/en 키 89 = KEYS 89` · `SLINT_KEYS + RUST_ONLY_KEYS` 분할을 함께 고정. `D-S8-5=A`(GUI 하네스 미도입) 준수 — 표면 실동작은 `S4-8` 수동 승계 |
| `S8-6` | `N6` | 마감 — 게이트 전구간, `docs/` 동기화(i18n 절), 회고 | `[Done]` | 게이트 전구간 재실행: build 경고 0 · **375 passed / 0 failed** · clippy 0. `docs/API.md` 에 **「국제화 (`pgml_editor::i18n`)」 절** 신설(공개 API 시그니처·두 계층 규칙·자리표시자·폴백 체인·적용 시점·강제 수단) · `docs/ARCHITECTURE.md` 에 모듈 트리(`i18n/`·`recent.rs`) + **「표면 라벨 계층」** 절 + Key Design Decisions 의 `Korean error messages` 항목을 `i18n single table (S8)` 로 대체. 회고 정본 [`sprint8_retrospective.md`](sprint8_retrospective.md). 보드 `kanban.md`·`.ai/kanban.md` Vaporization 완료 |

**미검증 예고:** 로케일 전환 실표시는 `S4-8` 수동 검증으로 승계한다 — 완료 선언은 사용자만 가능(`F4`).

---

## WS4 — 선택 서식 앵커 결선 (`plan_suggested` §10 12~13) `[Done]`

> **출처:** [`plans/plan_suggested.md`](plan_suggested.md:592) §10 체크리스트 12·13번 — Sprint 1~8 종료 후 남은 잔여.
> **게이트(실행 출력):** `cargo build --workspace` 성공 · `cargo test --workspace` **385 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` 경고 0. (착수 전 381 → **+4**)

| ID | 항목 | 상태 | 완료 기록 |
|:--:|---|:--:|---|
| `WS4-a` | 선택 범위 판정 순수 함수 분리 + 재현 테스트 | `[Done]` | `handlers::edit::wrap_tag_range()` 신설 — 역방향 선택(anchor > cursor) 정규화 · UTF-8 경계/범위 초과는 `None`(부분 변조 금지) · 빈 선택 캐럿은 여는 태그 뒤(기존 동작 보존). `apply_tag()` 는 위임만 남기고 음수 오프셋을 0 으로 클램프. 신규 3건 |
| `WS4-b` | Slint 선택 앵커 결선(U1 해소) | `[Done]` | U1 실측: Slint 1.17.1 `TextInput.anchor_position_byte_offset`(`i-slint-core-1.17.1/items/text.rs:750`) 존재 → (A)안 확정. `EditorCanvas.active-selection-anchor` 신설 + `TextInput changed anchor-position-byte-offset` 결선 + `MainWindow ↔ EditorCanvas` `<=>` 전파 + 라인 전환 시 앵커 리셋(stale 앵커 방어). 표면 계약 스모크 1건 신설 — **결선 전 FAILED 로 결함 재현 확인 후** 결선하여 통과 |

**미검증(완료 선언 아님):** 실제 창에서 드래그 선택 후 `[B]`/`[I]` 적용 시 **선택 구간만** 감싸지는지의 육안 확인은 하지 않았다 — `S4-8` 수동 검증 승계(`F4`, `D-S8-5`).

---

## WS6 — 표시 정밀도 (`plan_suggested` §10 19~20)

> **출처:** [`plans/plan_suggested.md`](plan_suggested.md:592) §10 체크리스트 19·20번.
> **게이트(실행 출력):** `cargo build --workspace` 성공 · `cargo test --workspace` **389 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` 경고 0. (착수 전 385 → **+4**: 표면 계약 2 + 표시 전용 색 변환 2)

| ID | 항목 | 상태 | 완료 기록 |
|:--:|---|:--:|---|
| `WS6-19` | 가상 행 높이 교체 — 픽셀 추정 제거, 행 인덱스 창 도입 | `[Done]` | 종전 `estimated-y: idx * 32` + 고정 28/32px 더미는 (a) 헤더(30/25/20px)·래핑(행 수)·코드·표에서 실제 높이와 어긋나 줄이 사라지고 (b) `viewport-height` 가 스크롤 중에 변해 스크롤이 튀었다. 교체: `virtualize-min-lines`(2000) 이하 문서는 **가상화 없이 실제 레이아웃만** 사용(정확), 초과 시 **행 인덱스 창**(`window-first = floor(content-top / row-height-max)`, `window-last = ceil((content-top + height) / row-height-min)`, 여유 6행)을 쓴다 — 경계를 행 높이 상한/하한에서 파생하므로 창은 항상 보이는 행을 포함하는 **상위집합**(줄 소실 불가). 고속 스크롤 자리표시자 축 제거(코드 블록 높이가 스크롤 중에 변하지 않는다). 자리표시자 높이는 `line.wrapped-rows.length × Theme.line-height-{body,h1,h2,h3}` 토큰 파생. 신규 테스트 2건: `virtualization_uses_row_index_window_not_pixel_estimate`, `hidden_row_placeholder_heights_follow_wrapped_row_count` |
| `WS6-20` | 표시 전용 변환 명시 | `[Done]` | `parse_color_to_slint()` 폴백이 **표시 전용**임을 문서화하고 복사 오염 경로가 없음을 확인(편집·복사는 `raw-text` 원문 사용, 색 변환은 Slint `Color` 변환에만 관여). `to_unicode_italic()` 은 Sprint 4 `S4-2`/`WS6-2` 에서 이미 제거됨 |

**미검증(완료 선언 아님):** 실제 창에서 스크롤 점프 소거·가상화 임계 초과 문서의 체감 성능은 육안/측정 대상이다 — `S4-8` 수동 검증 승계(`F4`, `D-S8-5` GUI 하네스 미도입). 성능 기준선(1천/1만/10만 줄)도 미측정이다.

---

## WS7 — 제품 정체성 기반 UX (`plan_suggested` §10 체크리스트 21~26)

> **출처:** [`plans/plan_suggested.md`](plan_suggested.md:592) §10 · 결함 인벤토리 `X1`~`X9`(§WS7).
> **WIP = 1:** 한 번에 한 축(`UX1`~`UX5`)만 `[In Progress]` 로 올린다.
> **보드 정합 (2026-12-11, 이슈 2 해소):** 잔여 5건(`WS7-22`·`WS7-23`·`WS7-21`·`WS7-25`·`WS7-26`)을 실행 보드 `.ai/kanban.md` 의 `[To Do]` 카드로 **전부 등록**했다. 종전 보드에는 `WS7-21` 1건만 있어 "다음 후보가 1건"으로 오독될 수 있었고, 원장과 보드의 작업 범위가 일치하지 않았다. WIP=1 은 "동시 `[In Progress]` 1건"을 뜻하며 **To Do 카드 수를 1로 제한하지 않는다**. 보드 자체는 로컬 전용 경로다(규칙 5).
> **게이트(실행 출력, `WS7-24` 시점):** `cargo build --workspace` 성공 · `cargo test --workspace` **414 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0**. (착수 전 410 → **+4**)

| ID | 축 | 항목 | 상태 | 완료 기록 |
|:--:|:--:|---|:--:|---|
| `WS7-24` | `UX5` | 포커스 링 토큰 신설 + WCAG AA 대비 측정 자동화 (`X7`) | `[Done]` | `Theme.focus-ring-{color,width,offset}` 신설([`theme.slint`](../pgml_editor/ui/theme.slint:48) — `#426745`·2px·2px). 적용 **4지점**: 검색 `find-input`·치환 `replace-input`([`editor.slint`](../pgml_editor/ui/editor.slint:286)), 표 셀 `cell-input`·제목 `title-input`([`table.slint`](../pgml_editor/ui/components/table.slint:267)) — 모두 **기존 wrapper 의 border 만 조건부로 켜서** 레이아웃 불변(폭·높이 diff 0, 신규 중첩 Rectangle 없음). 신설 [`theme_contrast_test.rs`](../pgml_editor/tests/theme_contrast_test.rs) 4건: ① 불투명 토큰 **12쌍** 텍스트 4.5:1 ② UI·링 **6쌍** 3:1(실측 `outline`/surface 4.27 · `focus-ring` surface 6.14 · canvas 5.06 · `#fff` 6.45 · `surface-container` 5.54) ③ 링 토큰 존재 + 두께 하한 2px ④ 4개 입력의 `has-focus` 결선 실재(`rgba()` 는 알파 합성 대상이라 계약에서 제외). **파서 실패 모드 2건을 실측으로 잡았다** — ① 선언 라인 뒤 `// 주석` 이 값을 오염 ② `export global Theme {` 들여쓰기. 둘 다 *테스트가 먼저 실패*해 드러났고 가드가 없으면 "토큰 0개 = 통과"로 조용히 새는 구조였다 |
| `WS7-21` | `UX1`·`UX2` | 편집·프리뷰 타이포·줄 높이·wrap 정합 (`X1`·`X3`) | `[To Do]` | 미착수 — `TextInput` preferred-height ↔ `PGMLRichLine` preferred-height 델타(0~1px) 측정이 선행 조건이고, GUI 하네스 미도입(`D-S8-5`)이라 `S4-8` 승계 대상 · **대장 레코드 `MV-MS-01`**(`measure: harness`, 임계 1px) |
| `WS7-22` | `UX3` | 서식 진입점 확충 (`X5`) — **완료** | `[Done]` | **선행 이력:** 속성별 닫기 태그(`X4`)는 `[/B]`/`[/I]`/`[/UL]` 로 이미 결선. **인라인 trio**(커밋 `9aba44c`): 취소선 `[CL]`/`[/CL]` · 강조 `[HL]`/`[/HL]` · 색상 `[C=red]`/`[/C]` — 툴바 버튼 3 + 콜백 3 + i18n 3키. **블록 quartet**(커밋 `8525fdb`): 신설 [`block_ops`](../pgml_editor/src/block_ops.rs) 순수 변환(단위 6) — `cycle_heading`(`[H1]→[H2]→[H3]→해제`) · `toggle_list_marker`(`- `/`* `/`#. `/`# `) · `toggle_quote_marker`(`> `) · `toggle_code_block`(`[CD]`/`[/CD]` 두 줄 삽입·제거, 닫힘 없는 블록은 여는 태그만 제거 = 오류 탈출) + `apply_line_transform` 단일 경로(IME 라이브 버퍼 규칙 유지) + 코드 블록은 줄 수 변화 → `push_history(None)` 문서 1스텝. **결함 2건을 실패 테스트로 먼저 확정**: ① 괄호 인자 내 쉼표를 속성 구분자로 오인 → `[RGB(255,0,0)]` 열림 미인식(토글 무한 삽입) ② `build()` 필드 매핑 누락. i18n 총 7키 추가(KEYS 94→101 · SLINT_KEYS 63→70). 게이트: **422 passed / 0 failed** · clippy `-D warnings` 경고 0 · build 성공. **미검증:** 버튼 클릭·표식 시각 반영은 GUI 육안 대상 — `S4-8` 승계 |
| `WS7-23` | `UX4` | 사이드바·툴바 접기, 본문 최대 폭, 상태바 정보 (`X8`·`X9`) — **완료** | `[Done]` | 커밋 `35ad4d1` · ① **본문 최대 폭**: `Theme.content-max-width`(960px) 신설 + `content-gutter = max(space-sm, (flickable.width − 최대폭)/2)` 좌우 대칭 클램프 — `wrap.rs` 행 분할·가상화 창 계산식 **무변경**(여백만 늘리는 구조 무변경 방식) ② **서식 묶음 접기**: TopBar 로컬 상태 `format-collapsed`(Rust 콜백 신설 **0** → `slint_smoke_test` 등록 1:1 무영향) + 툴팁 `toolbar.collapse` ③ **사이드바 키보드 도달성**: `Ctrl+B` 토글(기존 마우스 경로 유지) ④ **`X9` 는 선행 구현 확인**: 상태바가 위치·표 좌표(1-기반)·인코딩·언어를 이미 표시 → 재구현하지 않고 회귀 테스트로 고정 ⑤ 신설 [`layout_contract_test.rs`](../pgml_editor/tests/layout_contract_test.rs) 4건(원문 계약: 토큰 파생·조건부 접기·툴팁 로케일·상태바 항목). i18n 1키(KEYS 101→102 · SLINT_KEYS 70→71). 게이트: **426 passed / 0 failed** · clippy `-D warnings` 경고 0. **미검증:** 실제 픽셀 폭·접힘 거동은 GUI 육안 — `S4-8` 승계 |
| `WS7-25` | `UX1`~`UX5` | 레이아웃 불변·타이포 일치 측정(100회 전환 델타 0) | `[To Do]` | 미착수 — 측정 자체가 GUI 대상 · **대장 레코드 `MV-MS-02`**(`measure: harness`) |
| `WS7-26` | `UX5` | Golden Image 3해상도 회귀 기준 생성 | `[To Do]` | 미착수 — 회귀 탐지 전용(픽셀 유사도를 미적 지표로 쓰지 않는다, §WS7) · **대장 레코드 `MV-MS-03`**(`measure: harness`, 3해상도 × 상태 6종) |

**미검증(완료 선언 아님):** `WS7-24` 는 토큰·결선·대비 **수치**까지 검증했으나, 실제 창에서 링이 지각되는지(해상도·DPI 별)는 육안 대상이다 — `S4-8` 수동 승계(`F4`, `D-S8-5`).

> **대장 매핑(`S9A-4` 완료):** `WS7-22` → `MV-ED-37`~`MV-ED-43`(서식 진입점 7종) · `WS7-23` → `MV-SC-07`·`MV-SC-08`·`MV-SF-07`·`MV-SF-08` · `WS7-24` → `MV-SF-05`(신규 0 — `source` 에 `WS7-24` 추가) · `WS7-21`/`25`/`26` → `MV-MS-01`~`03`(`measure: harness`). 완료 기록이 판정 장부에 없는 승계처를 가리키던 결함(설계 §1.1-3)이 이 매핑으로 닫힌다.

---

## Phase 6 — FormatFlags 단일 비트필드 (ADR-003) `[Done]`

> **계약 SSOT:** [`plans/adr003_formatflags_decision_record.md`](adr003_formatflags_decision_record.md) — `F1=A F2=B F3=A F4=A F5=A F6=A F7=A` (사용자 승인 2026-12-10)
> **검토 대시보드:** [`plans/adr003_formatflags_dashboard.html`](adr003_formatflags_dashboard.html)
> **게이트(실행 출력):** `cargo build --workspace` 성공 · `cargo test --workspace` **397 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` 경고 0. (착수 전 389 → **+8**)

| ID | 항목 | 상태 | 완료 기록 |
|:--:|---|:--:|---|
| `M0` | git 원격 정규화(`F7=A`) | `[Done]` | `git remote rename PGML origin` + `branch --set-upstream-to=origin/main` + `ls-remote == rev-parse` 검증. 되돌리기: `remote rename origin PGML` |
| `M1` | ADR-003 확정 기록 + 명세 선개정 | `[Done]` | ADR-003 확정 기록(비트표·API·serde·Slint·검증·리스크·M0~M6) 신설 · `docs/API.md` `FormatFlags` 절 · `docs/MIGRATION_GUIDE.md` "SpanData v2.1" · `docs/ARCHITECTURE.md` "Single bitfield" · `docs/LANGUAGE_SPEC.md` §2 문법 불변 고지 |
| `M2` | `FormatFlags` + `SpanData` 교체 | `[Done]` | [`pgml/src/span.rs`](../pgml/src/span.rs:7) — 수제 newtype `FormatFlags(u8)`(`bitflags` 미도입), `#[serde(transparent)]`, `from_bits_truncate`(알려진 6비트만), `!` 연산자 미제공. `SpanDataWire` 로 구 bool 5필드 수용(`flags` 우선). 단위 5건(비트 고정·연산·truncate·구 JSON·우선순위) |
| `M3` | `ActiveAttrs` 교체 | `[Done]` | [`pgml/src/parser/inline.rs`](../pgml/src/parser/inline.rs:12) — `flags` 단일 필드 + `apply_open`/`apply_close` 비트 연산, `to_vec` 출력 순서 `B→I→UL→CL→HL→C` 동결(ADR §8.3) |
| `M4` | 소비처 갱신 | `[Done]` | [`editor_adapter.rs`](../pgml_editor/src/editor_adapter.rs:143) `flags.bits() as i32` 전달 · [`wrap.rs`](../pgml_editor/src/wrap.rs:71) `same_style` 8항→4항 축약 · `ui_renderer`/`italic_integrity`/`wrap_rows` 테스트 갱신 |
| `M5` | Slint 표면 | `[Done]` | `types.slint`: `SpanData` 6필드(`flags: int`) + `global FormatFlags`(6상수) + `pure public function has()`. `editor.slint` 5지점·`table.slint` 4지점 판정을 `FormatFlags.has()` 로 통일. 표면 계약 테스트 3건(값 1:1·bool 필드 부재·헬퍼 경유) |
| `M6` | 마감 | `[Done]` | 보드(`kanban.md`·`.ai/kanban.md`)·원장 동기화, 커밋, FF 푸시 |

> **계약 정정(실측):** **Slint 에는 비트 AND(`&`) 연산자가 없다**(파서 `expected ')'`) + 바인딩 호출 함수는 `pure` 필수(`Call of impure function`). 표면 판정은 `flags mod (2·bit) >= bit` 함수로 구현하고 ADR §6.2·API·MIGRATION 에 정정 기록.
> **미검증(완료 선언 아님):** 서식 표시의 시각 동일성(이탤릭·밑줄·취소선·강조)은 GUI 육안 검증 대상 — `S4-8` 승계(`D-S8-5`).

---

## A1~A4 — 승인 불필요 후보 4건 (보드 정합성 · 성능 기준선 · 렉서 계약)

> **범위:** 사용자 승인이 필요 없는 4건. 게이트(실행 출력): `cargo build --workspace` 성공 · `cargo test --workspace` **403 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0**. (직전 397 → **+6**: 렉서 계약 6)
> **미검증:** `cargo fmt --all -- --check` 는 여전히 실패(전역 276 diffs, 착수 전부터). 이번 4건이 만든 실패가 아니다.
> **수동 검증 인계:** 사용자 판정이 필요한 7영역 31항목을 [`plans/manual_verification_dashboard.html`](manual_verification_dashboard.html) 로 정리했다(체크·메모 로컬 저장 · 요약 복사 지원 · 자동 검증분은 상단에서 분리 표기).

| ID | 항목 | 상태 | 완료 기록 |
|:--:|---|:--:|---|
| `A1` | 보드·원장 정합성 정정 | `[Done]` | ① 승계 표 `S8-1`~`S8-3` `[Carried]` → `[Done]`(Sprint 8 절 수치 인용: 344/346/359). ② [`kanban.md`](../kanban.md) 백로그 판 `pgml-formatflags-000~004` To-Do → 완료(Phase 6/ADR-003, 397 passed). ③ `.ai/kanban.md` "다음 후보 `S8-1`~`S8-3`" **오기 정정**(이미 완료 항목을 후보로 적었음) + 승인 여부별 후보 분리 |
| `A2` | 핫픽스 보드 낡은 표기 정정 | `[Done]` | [`kanban_hotfix.md`](../kanban_hotfix.md) 4행의 `📋 To-Do` 를 코드 실측으로 교체: `pdf-002`(래핑 [`wrap_text_mm()`](../pgml_editor/src/pdf_renderer.rs:565) · 표 그리드 `build_table_layout()` · 폰트 폴백 토스트 [`toast.pdf_font_fallback`](../pgml_editor/src/handlers/file.rs:326)) · `ux-001`([`document_path`](../pgml_editor/src/handlers/mod.rs:92) + Save As 유도) · `ux-002`(WS6-2/ADR-003) · `perf-001`([`DEBOUNCE_MS = 150`](../pgml_editor/src/handlers/mod.rs) + [`request_refresh()`](../pgml_editor/src/handlers/mod.rs:527)). **남는 것:** PDF 육안 확인은 `S4-8` 수동 승계 |
| `A3` | 성능 기준선 측정 하네스 + 실측 | `[Done]` — 단, **결과가 신규 결함을 드러냄**(아래 `PERF-1`) | 신설 [`perf_baseline_test.rs`](../pgml_editor/tests/perf_baseline_test.rs) — `#[ignore]` 계측 하네스(기본 게이트 시간 영향 0). 4단계 계측(tokenize/parse/render/model), `PERF_SIZES`·`PERF_REPEATS` 로 규모·반복 조절. 산출물은 워크스페이스 루트 `.local_data/perf/baseline.md`(패키지 CWD 회피 — 절대 경로 조립) |
| `A4` | 렉서 계약 회귀 테스트 보강 | `[Done]` | [`lexer/tests.rs`](../pgml/src/lexer/tests.rs) 신규 6건: `table_tag_prefix_boundary_is_fixed`(`TBL`↔`TB` 접두 충돌·`[TBLX]` 비표) · `broken_table_tag_is_recovered_from_whole_line`(`]`/`[` 유실 복원) · `broken_table_tag_is_not_recovered_mid_line`(라인 시작 전용) · `footnote_tags_are_tokenized`(`[FN]`/`[FN 라벨]`/`[/FN]`) · `invalid_header_level_is_lexer_error`(`[H7]`/`[H0]` → `Token::Error`, 인라인은 리터럴) · `invalid_color_value_is_lexer_error`(`[C=#GGG]`). 실행: `cargo test -p pgml --lib lexer` → **28 passed** |

### 📉 A3 실측 결과 — 토큰화가 문서 길이에 대해 **2차(O(n²))** 다

측정 조건: **debug** 프로파일 · 반복 1회(중앙값 대신 단일 표본) · 워밍업 1회 선행. 절대 수치는 릴리스 성능이 아니며 **상대 지표**다.

| 논리 라인 | 토큰화(ms) | 증가율 | 파싱(ms) | 렌더(ms) | 모델(ms) | 토큰 | 블록 |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1,010 | 290.58 | — | 308.36 | 1.75 | 9.05 | 2,355 | 505 |
| 2,006 | 1,164.82 | **×4.01** | 1,190.40 | 2.58 | 16.27 | 4,679 | 1,003 |
| 4,010 | 4,903.39 | **×4.21** | 4,959.32 | 4.87 | 31.17 | 9,355 | 2,005 |
| 10,010 | 36,713.17 | **×7.49**(규모 ×2.5) | 37,849.12 | 26.43 | 141.75 | 23,355 | 5,005 |

- **판정:** 라인 2배 → 토큰화 시간 **약 4배**. 렌더·모델은 2배(선형). 즉 지연은 **토큰화 단일 단계**에서 발생한다.
- **100k 미측정(정직 기록):** 2차 증가율을 외삽하면 1회 계측에 **약 60분**(37s × 100). 이는 추정치이며 **측정값이 아니다.** 100k 기준선 확보는 `PERF-1` 해결 후로 미룬다.
  → **`PERF-1` 완료로 실측 확보:** 100,010라인 토큰화 **217.79ms** · 파싱 **331.52ms** · 렌더 132.72ms · 모델 835.07ms (debug, 워밍업 1 + 1표본). 10k→100k 규모 ×10 에 대해 토큰화 ×10.5 = **선형**.

**코드로 특정한 원인 2곳** (둘 다 분할 전 원본과 **같은 코드** — 이번 리팩터링이 만든 결함이 아니다):

1. [`next_text_run()`](../pgml/src/lexer/inline.rs:355) 등 — `remaining = &self.input[self.position..]` 는 **문서 잔여 전체**인데, 토큰마다 `remaining.chars().collect::<Vec<char>>()` 로 전체를 복사한다 → O(잔여) × 토큰 수 = **O(n²)**.
2. [`next_code_block_token()`](../pgml/src/lexer/code.rs:15) — `remaining.to_uppercase()` 로 **문서 잔여 전체를 대문자화**한 뒤 `starts_with("[/CD]")` 를 비교한다(코드 블록 라인마다 반복).

| ID | 항목 | 상태 | 비고 |
|:--:|---|:--:|---|
| `PERF-1` | 렉서 토큰화 O(n²) 제거 — 라인 경계 기반 스캔으로 교체 | `[Done]` | **실측(debug · 워밍업 1 + 1표본):** 10k 라인 토큰화 **26,569.55ms → 20.81ms**(×1,276) · 증가율 **×110~126 → ×9.05**(9.9배 규모 = 선형) · 100,010라인 217.79ms. 파싱도 23,641.87ms → 31.83ms(내부 재토큰화 포함). 구현: ①[`next_text_run()`](../pgml/src/lexer/inline.rs:350) — 잔여 전체 `Vec<char>` 수집 제거, `char_indices()` 로 바이트 오프셋 누적 ②[`next_code_block_token()`](../pgml/src/lexer/code.rs:24) — 라인 슬라이스 한정 + `code_close_at()` 선두 5바이트 `eq_ignore_ascii_case`(`to_uppercase()`·문자별 suffix `String` 생성 제거) ③[`next_escape_prefix()`](../pgml/src/lexer/inline.rs:327) — 첫 두 문자만 취하는 이터레이터화. **동작 무변경 증명:** 전체 **410 passed / 0 failed**(수정 전과 동일) · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0**. 산출물: `.local_data/perf/{before,before_sample2,after,after_100k}.md`. **미검증:** 없음(순수 최적화, GUI 무관) |

---

## Sprint 10 — 원장 정합 + 레이아웃 수정분 등재 `[Done]` (S10-6 차단 이월)

> **마감 요약 (실행 출력 기준)**
> - 게이트: `cargo build --workspace` 성공 · `cargo test --workspace` **444 passed / 0 failed / 3 ignored** · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0** (커밋 후 재실행 동일)
> - 원장: 항목 **85 → 92** (RD 13 · SC 9 · EX 5) · `gaps` 0 · 스키마 검증 위반 0
> - 커밋: `247c41c`(코드 16파일) + `fd91870`(문서 11파일) — 각각 독립 revert 가능
> - **미검증:** 신규 7항목의 화면 픽셀 판정(수동 검증 대기) · `MV-MS-01`~`03`(`measure: harness`, `D-S8-5=A` 차단)
> - 이월: `S10-6`(목록 화면 카드·미리보기, 소스 부재) — `D2=b` 결정만 확정
>
> **계획·결정 기록:** [`plans/sprint10_ledger_alignment_plan.md`](sprint10_ledger_alignment_plan.md)
> **선행 산출물:** [`plans/mola_rendering_fix_report.md`](mola_rendering_fix_report.md)(확정 결함 6건 · R3·R1 완료) · [`plans/remaining_work_plan.md`](remaining_work_plan.md)(`D1=A` 각주 인라인 · `D2=b` 경량 미리보기)
> **사용자 승인 결정:** `D-L1` 신규 7건 유지 · `D-L2` `MV-SC-07` 개정 · `D-L3` 기준서 포함 · `D-L4` `manual` + 자동 검증 범위 병기

| ID | 항목 | 상태 | 게이트 | 완료 기록 |
|:--:|---|:--:|---|---|
| `S10-1` | 원장 갱신 — `MV-SC-07` 개정 + 신규 7건 append(`RD-09`~`13` · `SC-09` · `EX-05`) | `[Done]` | JSON 파싱 + 대시보드 검사 1~3 | 항목 **85 → 92**(RD 8→13 · SC 8→9 · EX 4→5 · `gaps` 0). 필수 12필드·ID 정규식·legacy 전역 유일·도메인 번호 연속성 스크립트 검증 **위반 0**. `MV-SC-07` 은 `steps`·`fail_if`·`note` 개정(거터 공식·낡은 라인 인용 정정) |
| `S10-2` | 대시보드 재생성 + 검사 4 | `[Done]` | `--ignored` 하네스 → 일반 게이트 | `regenerate_dashboard` ok · `manual_verification_dashboard.html` 128,988B 갱신 · `cargo test --workspace` 전체 통과 |
| `S10-3` | 판정 기준서 신설 — 어휘·환경·증거 요건·승격·이관 절차 | `[Done]` | `cargo test --workspace` | [`plans/manual_verification_criteria.md`](manual_verification_criteria.md) 신설 — 설계 §5 가 SSOT 로 지정했으나 부재였던 파일. 항목 목록 복제 금지·`auto` 승격 3조건·라인 인용 회피 규칙 명시 |
| `S10-4` | 커밋 경계 정리 — 코드/문서 분할 커밋 계약 | `[Done]` | 게이트 3종 | **`247c41c`**(코드 16파일) + **`fd91870`**(문서 11파일). 커밋 후 게이트 재실행 444/0/3 · clippy 0. `CMT-2` 절 참조 |
| `S10-5` | 원장·로드맵 등재 | `[Done]` | 링크 위생 스윕 | 이 절 + [`sprint_roadmap.md`](sprint_roadmap.md) 개요 행 + 로컬 보드 갱신. 링크 위생 위반 **0**(`Documents/`·`.ai/`·`.serena/`·`.local_data` 클릭 링크 스윕) |
| `S10-6` | **(차단)** 목록 화면 카드·미리보기 (R2-1~R2-3) | `[Blocked]` | 소스 확보 후 재산정 | 이 워크스페이스 UI 컴포넌트 16종 인벤토리로 화면 부재 확인 · 결정은 `D2=b`(경량 미리보기 렌더러)로 확정 |

**완료 기준:** 항목 92 · `gaps` 0 · 대시보드 재생성 · 기준서 존재 · 게이트 3종 통과 · 수정분 커밋 확정.

---

## CMT — 완료 기록 ↔ 커밋 경계 정합 (이슈 1)

> **문제(2026-12-11 실측):** `WS7-24` 는 원장에서 `[Done]`(414 passed)로 올라갔으나 그 산출물이 **커밋되지 않은 채 작업 트리에만** 남아 있었다 — 완료 기록은 존재하나 **되돌리기 경계(커밋)** 가 없다. 원장 규칙 2는 "보드에서 행이 사라지는 시점에 `[Done]`" 만 규정했고 커밋 경계는 규정하지 않았다.
> **해소 방식:** 아래 2커밋으로 분리 커밋한다(코드 → 문서). 각 커밋은 **독립 revert** 가 성립해야 하며, 실행은 code 모드 소관이다. 게이트 재실행 결과를 완료 기록에 1줄 남긴 뒤 `[Done]` 으로 전이한다(규칙 3).

| ID | 커밋 | 포함 파일 | 계약 | 상태 |
|:--:|:--|:--|:--|:--:|
| `CMT-1a` | 코드 — WS7-24 UX5 포커스 링 | `pgml_editor/ui/theme.slint` · `pgml_editor/ui/editor.slint` · `pgml_editor/ui/components/table.slint` · `pgml_editor/tests/theme_contrast_test.rs`(미추적 → 신규 추가) | 커밋 `595875d` — `feat(ui): WS7-24 포커스 링 토큰 + WCAG AA 대비 계약 (UX5 접근성)`. 4 files changed / +266 −6. revert 만으로 링 도입 이전 상태 복원 | `[Done]` |
| `CMT-1b` | 문서 — 원장·계획·보드 동기화 + 링크 위생 | `plans/project_backlog.md` · `plans/plan_suggested.md` · `README.md` · `docs/ARCHITECTURE.md` · `kanban.md` · `plans/sprint1_stabilization.md` · `plans/sprint5_decision_record.md` · `plans/sprint5_decision_dashboard.md` (보드 `.ai/kanban.md` 는 로컬 전용이므로 커밋 제외) | 이슈 2(보드 정합)·이슈 3(링크 위생, 규칙 5) 정정을 함께 담았다. 코드 변경 0 | `[Done]` |

**완료 기록 (실행 출력):** 게이트 재실행 — `cargo build --workspace` 성공 · `cargo test --workspace` **414 passed / 0 failed**(133+220+5+3+8+10+3+3+11+10+4+4, ignore 2) · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0**. WS7-24 시점 기준선(414)과 **정확히 일치** → 커밋 진행. 링크 위생 검증: `\]\([^)\s]*(Documents/|\.ai/|\.serena/|\.local_data)` 스윕 결과 **0건**(커밋 대상 md 전체).

**선행 조건:** 두 커밋 직전에 `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings` 를 실행해 **414 passed / 0 failed / 경고 0**(WS7-24 시점 기준선) 유지 여부를 확인한다. 수치가 다르면 커밋하지 않고 실측값을 이 절에 기록한다.

### CMT-2 — Sprint 10 수정분 (Mola_mola 렌더링 결함 + 원장 정합)

| ID | 커밋 | 포함 파일 | 계약 | 상태 |
|:--:|:--|:--|:--|:--:|
| `CMT-2a` | 코드 — 레이아웃·렌더 결함 6건 + R3(명명색 단일화)·R1(각주 인라인) | `pgml/src/{span,renderer}.rs` · `pgml_editor/src/{ui_renderer,editor_adapter,html_renderer,pdf_renderer,wrap}.rs` · `pgml_editor/src/ui/{code,misc}.rs` · `pgml_editor/src/handlers/mod.rs` · `pgml_editor/ui/{editor,theme}.slint` · `pgml_editor/ui/components/table.slint` · `pgml_editor/tests/{layout_contract_test,render_fidelity_test,named_color_consistency_test}.rs` | 코드 커밋만 revert 해도 문서 계약이 깨지지 않는다 — 신규 테스트 2파일이 같은 커밋에 함께 되돌아간다 | `[Done]` — `247c41c` (16 files changed, +724 −88) |
| `CMT-2b` | 문서 — 원장·기준서·보고서·스펙·로드맵 | `plans/manual_verification_ledger.json` · `plans/manual_verification_dashboard.html`(생성물) · `plans/manual_verification_criteria.md` · `plans/mola_rendering_fix_report.md` · `plans/remaining_work_plan.md` · `plans/sprint10_ledger_alignment_plan.md` · `plans/sprint5_decision_record.md` · `plans/project_backlog.md` · `plans/sprint_roadmap.md` · `docs/LANGUAGE_SPEC.md` | **대장 ↔ 대시보드 쌍은 같은 커밋**이어야 검사 4 가 리뷰 시점에 성립한다(대장만 커밋하면 게이트 실패 상태가 이력에 남는다) | `[Done]` — `fd91870` (11 files changed, +883 −5) |

**게이트(실행 출력):** `cargo build --workspace` 성공 · `cargo test --workspace` **444 passed / 0 failed / 3 ignored** · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0**.
`clippy` 첫 실행에서 `collapsible_if` 1건(`ui_renderer.rs` 각주 본문 부착부)이 걸려 `let`-체인으로 병합한 뒤 재실행 통과 — **수치를 먼저 적지 않고 실행 후 기록**했다.
**미커밋 상태:** 두 커밋 모두 아직 실행 전이다. 규칙 6 에 따라 `S10-4` 는 `[In Progress]` 유지.

---

## 원장 운영 규칙

1. **추가만 한다.** 완료·기각된 행도 삭제하지 않는다(기각은 `[Blocked]` + 사유 1줄).
2. **상태 변경은 즉시.** 보드에서 행이 사라지는 시점(완료)에 원장 상태를 `[Done]` 으로 올린다 — 두 파일이 어긋나면 원장이 정본이다.
3. **수치 위조 금지.** 게이트 결과는 실제 실행 출력만 기록한다(미실행이면 `미검증` 표기).
4. **스프린트 마감 시** 해당 스프린트 절 상단에 마감 요약(테스트 수치·미검증 항목·이월 목록)을 1블록 추가한다.
5. **링크 위생.** 커밋 대상 문서에서 **git-ignored 경로를 클릭 가능한 링크로 쓰지 않는다** — 인라인 코드 + `로컬 전용 · 저장소 미수록` 표기로만 참조하고, 해석 가능한 정본(`docs/`, `plans/`)을 함께 링크한다. 대상 경로 인벤토리(근거 [`.gitignore`](../.gitignore)): `Documents/`(`:43`) · `.ai/`(`:38`) · `.serena/`(`:40`) · `.local_data`(`:17`). 위반은 "문서가 가리키는 파일이 체크아웃에 없다"는 형태로만 드러나므로 마감 링크 점검에 이 항목을 포함한다. 정본 서술: [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md) Document Directory Policy.
6. **커밋 경계 = 완료 경계.** `[Done]` 은 그 산출물이 **커밋으로 확정된 시점**에만 올린다. 커밋 전 산출물은 `[To Do]`/`[In Progress]` 로 두고, 분할 커밋 계약은 `CMT` 절에 적는다 — 완료 표기와 실제 이력이 어긋나면 되돌리기 경계가 사라진다.
