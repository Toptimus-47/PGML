# Sprint 6 결정 대시보드 — 구조 확장 및 마감 (Markdown 사본)

> **대상:** [`plans/sprint_roadmap.md`](sprint_roadmap.md:149) Sprint 6 · **대시보드(원본):** [`plans/sprint6_decision_dashboard.html`](sprint6_decision_dashboard.html)
> **선행:** Sprint 1~5 종료(closed) · `S4-8`(GUI 수동 검증)은 미검증 승계 · **WIP = 1**
> **공통 검증:** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets` (경고 0)
> **사용법:** HTML 대시보드에서 D1~D10 을 선택 → 하단 요약의 `Sprint6 D1=A D2=A …` 확정 코드를 회신 → ADR-S6 결정 기록·SDD 동결 후 구현 착수.

> ### ✅ 확정 접수 (2026-07)
> **확정 코드:** `Sprint6 D1=A D2=A D3=A D4=A D5=A D6=A D7=B D8=B D9=A D10=A`
> (권장안 대비 **D8 만 B 로 변경** — Rust `tr()` + 로케일 JSON 체계 채택)
>
> **분할 확정:** 확정 `D8=B` 가 UI 배선 전량 변경 + XDG 의존을 동반해 Sprint 6 규모가 급증했으므로,
> 사용자 허가(Sprint 7·8 연장)에 따라 **Sprint 6 범위를 코어 문법으로 제한**하고 잔여를 Sprint 7·8 로 분할했다.
> - 분할 계약 SSOT: [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md)
> - Sprint 6 결정 기록(ADR-S6): [`plans/sprint6_decision_record.md`](sprint6_decision_record.md)
> - **D1 개정:** "전체 7항목 순차" → **"ADR 선행 + 코어 한정 + 7·8 분할"** (ADR 선행 원칙만 유지)

---

## 0. 실측 근거 (2026-07 현재 코드)

| 로드맵 항목 | 현행 코드 | 격차 |
|---|---|---|
| 중첩 목록·인용문 (R11) | AST는 중첩 지원([`ListItem.children`](../pgml/src/ast.rs:131), [`BlockQuote.children`](../pgml/src/ast.rs:115)) / 파서는 평탄([`parse_list()`](../pgml/src/parser/block.rs:223) = 항목당 Paragraph 1개) / lexer `is_line_start` 로 들여쓴 표식 미인식 / 렌더러가 비-Paragraph 자식 **폐기**([`render_list_block()`](../pgml_editor/src/ui/list.rs:19)) | 명세 §1.4·§1.5 에 중첩 규칙 **부재**, 렌더 라인 수가 `items.len()` 기반 → raw 1:1 불변식 위험 |
| 직렬화기·포맷터 (R13) | 문서 단위 AST→PGML **없음**, 표만 [`try_to_pgml_markup()`](../pgml_editor/src/table_editor.rs:157) | 배치(코어/에디터)와 정규화 강도 미정 |
| 사이드바·메뉴 (R7·R8) | ☰/메뉴 6항목 동작 ✅, Settings 패널 + [`on_table_edit_mode_changed`](../pgml_editor/src/handlers/mod.rs:529) 저장 ✅ | `Recent Documents`/`Explorer`/`Guide`/`Cloud` 패널·데이터 없음, `settings-opened` Rust 미배선 |
| i18n (R26) | Slint 사용자향 문자열 전부 영어(`WORKSPACE`, `Open File` …) | 전역 규칙(한국어) **위반** |
| escape_html (R14) | [`escape_html()`](../pgml/src/span.rs:30) 단일 인코딩 정상 + 테스트 4건, [`html_renderer.rs`](../pgml_editor/src/html_renderer.rs:87) 1회 적용 | 코드 수정 불필요 — 정책 명문화만 |
| 자동 저장·복구 (R28) | [`atomic_write()`](../pgml_editor/src/handlers/file.rs:71) 만 존재 | 스냅샷·복구 경로 전무 |
| 테스트 보강 (R24·R25) | 실제 PGML 픽스처 1종, Slint 자동화 부재 | 픽스처 확대 + UI 스모크 여부 결정 필요 |

---

## 1. 고정 A안 (재론 없음)

| ID | 확정 내용 |
|:--:|---|
| F1 | **escape_html 정책** — 문자 단위 단일 인코딩(`& → &` 포함) 유지, 코드/일반 텍스트 동일 규칙을 [`docs/API.md`](../docs/API.md) 에 명문화. “기존 엔티티 보존(이중 인코딩 회피)” 방식은 원문 손실 위험으로 채택하지 않음 |
| F2 | **실제 PGML 픽스처 확대** — XML mockup(`sample_basic/complex/error.pgml`)은 mock_parser 전용 유지, 실제 문법 픽스처(목록·중첩·표·각주 조합) 추가 |
| F3 | **메뉴·☰ 현행 유지** — 동작 중인 [`menu-clicked`/`show-menu`](../pgml_editor/ui/editor.slint:1075) 및 파일 메뉴는 변경하지 않고 미배선 항목만 채움 |
| F4 | **`S4-8` GUI 수동 검증 분리 유지** — Sprint 6 백로그에 포함하지 않음(검증 주체 = 사용자) |

---

## 2. 선택 항목 요약 (D1 ~ D10)

| # | 질문 | A (권장 여부) | B | C | D |
|:--:|---|---|---|---|---|
| D1 | Sprint 6 범위·순서 | **A → ADR-S6 선행 + 코어 한정 (✅ 확정·개정)** | 문서 구조 우선(중첩+직렬화기) | 주변 기능 우선 | i18n 최우선 |
| D2 | 중첩 문법 | **선행 탭 1개 = 1단계, 공백 4개 관용 (권장)** | 선행 공백 2칸 = 1단계 | 명시적 중첩 태그 | 중첩 미지원 확정(기각) |
| D3 | 중첩의 라인 매핑 | **raw 1줄 = ProcessedLine 1개 + `indent_level` (권장)** | 한 줄 병합 렌더 | 원본 텍스트 그대로(기각) | A안 + 표·코드블록 중첩 제외 |
| D4 | 직렬화기 배치 | **`pgml` 코어 `serializer` + 표 규칙 승격 (권장)** | `pgml_editor` 전용 | raw 정규화만(기각) | A안 + 편집기 위임 래퍼 명시 |
| D5 | 포맷 정규화 강도 | **보수적(구조만, 표기 보존) (권장)** | 완전 정규화 | A안 + 위반 리포트 | 정규화 파일 별도 저장 |
| D6 | 최근 문서 저장소 | **`.local_data/recent.json` (권장)** | `.preferences` 필드 추가 | XDG 경로 | 메모리 전용 |
| D7 | 설정 경로(ADR-004 D2) | 현행 유지·범위 외 기록 | **XDG 이전 + 마이그레이션 (권장)** | 이중 지원 | XDG 이전·마이그레이션 없음 |
| D8 | i18n 방식 | 한국어 하드코딩 + `ui/strings.slint` | **B → Rust `tr()` + 로케일 JSON (✅ 확정)** | 영어 유지(규칙 위반) | A안 + 한/영 토글 |
| D9 | 자동 저장·복구 | **주기 스냅샷 + 시작 시 복구 프롬프트 (권장)** | 종료 시에만 | 원본 직접 저장(기각) | A안 + 버전 3개 롤링 |
| D10 | Slint 자동화 테스트 | **최소 스모크 (권장)** | 범위 외(S4-8 통합) | 전체 시나리오 자동화 | A안 + 불변식 회귀 강화 |

> **확정 코드:** `Sprint6 D1=A D2=A D3=A D4=A D5=A D6=A D7=B D8=B D9=A D10=A`
> (D7 은 권장대로 B — ADR-004 D2 미이행 항목을 해소한다. D8 은 권장 A 대신 **B** 채택 — 다국어 확장 대비.)
>
> **분할 후 각 결정의 착지점:** `D1·D2·D3` = Sprint 6 · `D4·D5·D7·D9` = Sprint 7 · `D6·D8·D10` = Sprint 8 (`F1`~`F4` 는 원 소속 유지)

---

## 3. 항목별 핵심 근거 요약

### D2 — 중첩 문법
- ADR-004 **G2**(탭 = 정본 구분자, 공백 4개 = 읽기 관용)와 일관되므로 A안(탭 1개 = 1단계)이 SSOT 파편화를 막는다.
- lexer 는 현재 `is_line_start`(앞에 `\n` 만) 조건에서만 `- `/`> `/`#. ` 를 표식으로 인정 → 선행 공백 있는 표식은 **리터럴 텍스트**([`mod.rs`](../pgml/src/lexer/mod.rs:157)).
- 구현 형태: `Token::UnorderedList { indent }` / `OrderedList { indent }` / `BlockQuote { indent }` 로 깊이 전달.

### D3 — 라인 매핑
- 현행 [`list_raw_line_count()`](../pgml_editor/src/ui/list.rs:10) = `items.len()`. 중첩 시 1 항목이 N raw 줄을 점유 → 줄번호·캐럿·표 편집 매핑이 어긋난다.
- A안: 렌더 시 블록 트리를 **깊이 우선 평탄화**하며 `ProcessedLine.indent_level`(Slint `LineData.indent-level`) 기록 → raw 1:1 유지.
- 회귀 테스트로 “평탄화 순서 = raw 줄 순서”를 고정한다.

### D4 — 직렬화기
- 표 규칙(별칭 보존 G4, 탭 정본 G2, 셀 수 G3)이 이미 [`try_to_pgml_markup()`](../pgml_editor/src/table_editor.rs:157) 에 구현돼 있으므로, 코어 `pgml::serializer` 로 승격하고 `table_editor` 는 위임하도록 정리(중복 규칙 제거).

### D7 — 설정 경로
- ADR-004 D2(“설정은 OS 사용자 설정 경로”) 미이행. 현행은 CWD 상대 `.local_data/.preferences`([`config.rs`](../pgml_editor/src/config.rs:22)) → 실행 디렉터리마다 설정이 분리된다.
- B안 채택 시 “캐시·임시 = `/.local_data`, 사용자 설정 = XDG” 경계를 SDD 에 명시해 전역 규칙과의 해석 충돌을 봉인한다.

### D8 — i18n
- 대상: 사이드바 라벨([`NavItem`](../pgml_editor/ui/editor.slint:526)), Settings 패널([`editor.slint`](../pgml_editor/ui/editor.slint:1184)), 메뉴 항목, 다이얼로그 제목(`Open File` 등), 툴팁.
- A안은 Slint 컴파일 구조를 유지하면서 문구를 단일 모듈로 집중 — 후속 다국어화(로드맵 외) 대비 추출 지점 확보.

### D9 — 자동 저장
- 스냅샷 위치: `.local_data/autosave/session.pgml` (규칙 준수) · 원본 파일 무접촉 · 정상 저장/새 문서 시 삭제 · 시작 시 존재하면 “복구/폐기” 선택.
- 디바운스 타이머(S4-3) 재사용으로 트리거 중복을 피한다.

---

## 4. 공통 리스크

| # | 리스크 | 완화 |
|:--:|---|---|
| R1 | 중첩이 raw 1:1 매핑을 깨 줄번호·캐럿 회귀 | D3=A/D + 평탄화 순서 회귀 테스트 |
| R2 | 직렬화기·`table_editor` 규칙 이원화 | 코어 단일 구현 승격 후 위임(D4) |
| R3 | 포맷 실행의 대량 diff | D5 보수적 정규화 + Undo 1스텝 |
| R4 | i18n 전환 중 문구 누락 | `ui/strings.slint` 단일 모듈 + 잔존 영어 검사 |
| R5 | 자동 저장 스냅샷 오적용 | 경로 분리 + 복구는 명시적 사용자 선택만 |
| R6 | 스프린트 규모 초과(WIP=1 훼손) | **발생 확정 — Sprint 7·8 로 분할**(아래 §5), 태스크 완료 즉시 칸반 제거, 태스크별 `build/test/clippy` 게이트 |

---

## 5. 분할 확정 (R6 실현 대응)

`D8=B` 확정으로 원 Sprint 6(7개 작업군)은 단일 스프린트로 수용 불가가 되었다. 3개 축으로 분해한다.

| Sprint | 주제(단일 축) | 포함 결정·항목 | 태스크 |
|:--:|---|---|:--:|
| **6** | 문법 확장 + 불변식 고정 | `D2`(중첩 문법) · `D3`(라인 매핑) · `R24`(픽스처) · `R14/F1`(escape) | 4 |
| **7** | 문서·설정 I/O 계층 | `D4`(직렬화기) · `D5`(포맷) · `D7=B`(XDG) · `D9`(자동 저장) · `R8`(부분) | 5 |
| **8** | UI 표면 완성·언어 정책·UI 게이트 | `D6`(최근 문서) · `R7`/`R8`(잔여 패널) · `D8=B`(i18n) · `D10`(Slint 스모크) | 5 |

**경계 규칙:** ①위험 격리(중첩은 안전망과 동일 스프린트) ②공유 지점 1회 개정(`config.rs`/`main.rs` = D7·D9) ③표면 확정 후 전량 치환(i18n은 S8).

**Sprint 6 비포함(이관):** 직렬화기·포맷터·XDG·자동 저장 → Sprint 7 / 최근문서·사이드바·i18n·Slint 스모크 → Sprint 8 / `S4-8` GUI 수동 검증 → 사용자 수행(승계 유지, `F4`).

> 상세 이관 표·의존 그래프·리스크는 [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md) §4~§9 참조.
