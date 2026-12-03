# ADR-S8 — Sprint 8 UI 표면 완성·언어 정책 결정 기록 (SSOT)

> **문서 유형:** 스프린트 결정 기록 + 마일스톤/롤백 계약. §2 의 계약은 불변이며, 코드·테스트는 이 계약을 따른다.
>
> **상위 문서:** [`plans/sprint_roadmap.md`](sprint_roadmap.md) Sprint 8 · **분할 경계:** [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md:101) §5 · **선행 스프린트:** [`plans/sprint7_decision_record.md`](sprint7_decision_record.md) (종료 · 334 passed / 경고 0)
>
> **확정 코드(동결 완료 · 사용자 승인):** `Sprint8 D-S8-1=A D-S8-2=A D-S8-3=A D-S8-4=A D-S8-5=A` — `S8-0` 에서 **동결**했다(S7 `S7-0` 과 동일 절차). 착수 후 이 코드는 변경하지 않으며, 변경이 필요하면 `S8-0` 으로 되돌아가 본 문서를 먼저 개정한다.
>
> **공통 게이트(모든 마일스톤):** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings` (경고 0 · 테스트 전체 통과)
>
> **WIP = 1** · 완료 태스크는 [`kanban.md`](../kanban.md) 에서 즉시 제거(Vaporization) · 상태 이력은 [`plans/project_backlog.md`](project_backlog.md) 원장이 정본

---

## 1. 확정 요약 (권고 기본값)

| 결정 | 제안 | 내용 | 이 결정이 막는 것 |
|:--:|:--:|---|---|
| `D-S8-1` | **A** | **최근 문서 저장 파일 = `${XDG_CACHE_HOME}/pgml-editor/recent.json`** (`PgmlPaths::cache_dir()` 재사용, `PGML_CACHE_DIR` 오버라이드 자동 적용). `.local_data` 는 리포 내 개발·테스트 전용 유지 | 분할 계획 §5 가 적은 `.local_data/recent.json` 을 그대로 따르면 S7 `D-S7-2=A` 경계를 뒤집게 되어 "실행 디렉터리마다 최근 목록이 갈리는" 결함이 재발한다 |
| `D-S8-2` | **A** | **문자열 주입 = `in-out property <Strings>` 단일 구조체** + Rust 가 로케일 JSON 을 읽어 채운다. 개별 `string` 속성 다수 주입은 채택하지 않는다 | 속성 100개 주입으로 `editor.slint` 가 비대해지고 키 추가마다 3곳(JSON·struct·property)을 고쳐야 하는 구조 |
| `D-S8-3` | **A** | **키 누락 폴백 = ko 로케일 값 → 없으면 키 원문 반환**. 로딩 실패(파일 부재·파싱 오류)는 **ko 내장 기본값**으로 폴백하고 토스트 1회 | 빈 문자열 라벨(빈 버튼·빈 메뉴)로 UI 가 비는 현상 |
| `D-S8-4` | **A** | **en 로케일은 ko 키 전량과 1:1 대응**(빈 값 금지, 검사로 강제). ko 100% 한국어 / en 100% 영어 | "ko 만 완비하고 en 은 반쪽" 상태가 sweep 이후 굳어지는 것 |
| `D-S8-5` | **A** | **Slint 스모크는 순수 계층 검증으로 고정** — `document_to_line_model()` + 렌더 불변식. `i-slint-backend-testing` 등 GUI 하네스 신규 도입은 범위 외 | GUI 백엔드 의존 추가로 CI/헤드리스 환경이 깨지는 것. 실제 화면 확인은 `S4-8`(사용자) 소관 유지 |

### 1.1 `D-S8-1` 이 분할 계획을 개정하는 이유(실측)

| 근거 | 현행 코드 | 함의 |
|---|---|---|
| [`paths.rs`](../pgml_editor/src/paths.rs:22) | `LEGACY_DATA_DIR = ".local_data"` 는 **CWD 상대** | 최근 목록이 실행 디렉터리마다 달라진다 |
| [`sprint7_decision_record.md`](sprint7_decision_record.md) §2.3 | `.local_data` = **리포 내 개발·테스트 전용**으로 축소 해석 | 사용자 상태(최근 문서)를 여기 두면 S7 계약과 충돌 |
| [`paths.rs`](../pgml_editor/src/paths.rs:76) | `autosave_dir()` 가 이미 캐시 경로를 사용 중 | 세션 파생 데이터의 선례가 캐시다 — 최근 목록도 같은 등급 |

→ 분할 계획 §5 의 `.local_data/recent.json` 문구는 **경로 정책 확정 이전 문서**이므로 본 ADR 이 개정한다(경계 문서 §5 에도 개정 표기를 남긴다).

---

## 2. 계약

### 2.1 최근 문서 저장소 계약 (`S8-1`)

**배치:** `pgml_editor/src/recent.rs` (신규). 경로는 [`PgmlPaths`](../pgml_editor/src/paths.rs:26) 에 위임하고 **문자열 조립 금지**.

```rust
pub struct RecentEntry { pub path: String, pub opened_at_ms: u64 }   // 표시명은 UI 가 파일명에서 파생
pub struct RecentStore { /* path: PathBuf */ }
impl RecentStore {
    pub fn from_paths(paths: &PgmlPaths) -> Self;
    pub fn load(&self) -> Vec<RecentEntry>;              // 깨진 파일 → 빈 목록(크래시 금지)
    pub fn record(&self, path: &Path, now_ms: u64) -> io::Result<()>; // 기록(중복 제거·상한 적용)
    pub fn clear(&self) -> io::Result<()>;               // 멱등
}
```

| 규칙 | 값 | 근거 |
|---|---|---|
| 최대 개수 | **10** (초과 시 오래된 것부터 제거) | 목록이 길어지면 사이드바를 덮는다 |
| 중복 | 같은 경로는 **1건으로 병합**하고 시각만 갱신(최상단 이동) | 같은 파일 10번 열면 목록이 1건이어야 한다 |
| 기록 시점 | 파일 열기 성공 · 저장 성공(Save As 포함) | 실패한 열기는 기록하지 않는다 |
| 쓰기 실패 | **무시**(토스트 없음) | 최근 목록 실패가 문서 열기/저장을 막으면 안 된다 |
| 표시 | 존재하지 않는 경로는 목록에 남기되 열기 실패 시 토스트 1회 | 파일 삭제 여부 검사는 I/O 비용이 크다 |

### 2.2 i18n 코어 계약 (`S8-3`)

**배치:** `pgml_editor/src/i18n/` — `mod.rs`(로더·폴백), `catalog.rs`(구조체·검사). 로케일 데이터는 `pgml_editor/assets/locales/{ko,en}.json`.

```rust
pub fn tr(locale: &Locale, key: &str) -> String;      // ko 폴백 → 키 원문
pub struct Strings { /* 표면 라벨 그룹 */ }           // Slint `Strings` 와 1:1
pub fn load_strings(locale: &Locale) -> (Strings, LoadOutcome); // LoadOutcome::Loaded | Fallback(reason)
```

| 항목 | 계약 |
|---|---|
| 로드 위치 | **시작 시퀀스 ②(`load_configuration`) 직후 1곳** — S7 `S7-4b` 가 고정한 삽입 지점 |
| 설정 필드 | `Preferences.language: Locale`(`#[serde(default)]`, 기본 = `Ko`) — S7 이 XDG 경로를 확정했으므로 추가만 하면 된다 |
| 폴백 | 파일 부재·파싱 실패 → **내장 ko 기본값** + 토스트 1회(`// i18n:S8` 아님 — S8 에서 신규 문자열은 로케일 경유) |
| 키 누락 | ko 값 → 없으면 **키 원문**. 빈 문자열을 반환하지 않는다 |
| 검사 | `ko`/`en` 키 집합 **동일** + 빈 값 0 을 단위 테스트로 고정 |

### 2.3 사이드바 패널 계약 (`S8-2`)

| 패널 | 최소 구현(완료 기준) |
|---|---|
| Recent | 최근 목록 10건 표시 + 클릭 시 열기(`confirm_save_if_dirty` 경유) + 빈 상태 문구 |
| Explorer | **현재 문서 정보**(파일명·경로·줄 수·수정 여부) + "다른 파일 열기" 동작. 파일 트리 탐색은 범위 외 |
| Guide | PGML 문법 요약 정적 목록(헤딩/목록/표/코드/인용/각주) — 문서 링크가 아니라 **인라인 정적 텍스트** |
| Cloud | **미구현 상태를 명시**(비활성 표시 + 사유 문구). 가짜 동기화 동작 금지 |

> **원칙:** 빈 Placeholder 를 "데이터가 있는 것처럼" 보이게 만들지 않는다. 미구현은 미구현으로 표시한다(`F4` 정신 — 미검증·미구현을 완료로 선언하지 않는다).

### 2.4 전량 치환 sweep 계약 (`S8-4`)

1. **입력은 grep 결과 + 전량 문자열 조사다.** `// i18n:S8` 마커 목록만 입력으로 쓰지 않는다 — 마커 없는 기존 한국어 재사용 문구(예: `NOTICE_START_FALLBACK`)가 누락된다([`sprint7_retrospective.md`](sprint7_retrospective.md) §5 정직 기록).
2. 대상: `editor.slint`(사이드바·설정·메뉴·다이얼로그·툴팁·상태바) · `theme.slint`(문자열 없음 확인) · Rust 사용자향 문자열(토스트·대화상자·에러 노출).
3. **잔존 영문 검사:** `editor.slint` 의 사용자향 `Text { text: "…" }` 리터럴 중 `strings.*` 바인딩이 아닌 것이 0 이어야 한다(테스트로 고정).
4. 기술 식별자(`PGML`, `WYSIWYG`, `HTML`, `Markdown`, `PDF`, `Untitled.pgml`)는 번역 대상이 아니며 **허용 목록**으로 명시한다.

### 2.5 Slint 최소 스모크 계약 (`S8-5`)

| 검사 | 내용 |
|---|---|
| 모델 불변식 | `document_to_line_model()` 출력의 행 수 = `ProcessedLine` 수, `spans` 텍스트 보존 |
| 표면 계약 | `MainWindow` 선언 콜백 32종 + `settings-opened` = 등록 집합과 **1:1**(S7 §4 감사표를 테스트로 고정) |
| 문자열 계약 | `Strings` 필드 수 = 기본 로케일 JSON 최상위 키 수 |
| 금지 | GUI 백엔드 신규 의존, 창 생성 스모크(헤드리스 환경 파손) |

---

## 3. 마일스톤과 롤백 계약

각 마일스톤은 **독립 커밋 경계**이며 경계마다 전체 게이트를 실행한다. 롤백은 "해당 커밋 revert" 만으로 성립해야 한다.

```mermaid
flowchart TD
    N0[N0 ADR-S8 동결 + 보드 시드] --> N1[N1 최근 문서 S8-1]
    N1 --> N2[N2 사이드바 패널 S8-2]
    N2 --> N3[N3 i18n 코어 S8-3]
    N3 --> N4[N4 전량 치환 S8-4]
    N4 --> N5[N5 Slint 스모크 S8-5]
    N5 --> N6[N6 마감 S8-6]
```

| 마일스톤 | 태스크 | 게이트 | 롤백 절차 | 되돌아가는 파일 |
|:--:|---|---|---|---|
| `N0` | `S8-0` | 문서 링크 점검 | 단일 커밋 revert | 본 문서, `project_backlog.md`, `kanban.md` |
| `N1` | `S8-1` | 전체 게이트 | 커밋 revert + `recent.json` 삭제 | `recent.rs`(신규), `handlers/file.rs`, `editor.slint`(Recent 패널) |
| `N2` | `S8-2` | 전체 게이트 | 커밋 revert(패널은 데이터 소비자만) | `editor.slint` |
| `N3` | `S8-3` | 전체 게이트 | 커밋 revert — 로케일 파일은 잔존해도 무해 | `i18n/`(신규), `types.slint`, `startup.rs` 1지점, `config.rs` |
| `N4` | `S8-4` | 전체 게이트 + 잔존 영문 검사 | 커밋 revert(치환만 되돌림 — **코어는 잔존 무해**) | `editor.slint` |
| `N5` | `S8-5` | 전체 게이트 | 커밋 revert(테스트만) | `pgml_editor/tests/` |
| `N6` | `S8-6` | 전체 게이트 + 문서 동기화 | 커밋 revert | `docs/`, `plans/` |

**순서 근거:** `N4`(전량 치환)를 `N3`(코어) 뒤에 두고 `N2`(패널)를 그 앞에 둔다 — 표면이 확정되기 전에 치환하면 패널 추가마다 재작업이 발생한다(분할 계획 §2-3).

---

## 4. 리스크 및 완화

| # | 리스크 | 완화 |
|:--:|---|---|
| `R1` | ko/en 키 불일치로 특정 화면만 영어/한국어 혼합 | §2.2 키 집합 동일 검사 + §2.4 잔존 영문 검사 |
| `R2` | 전량 치환에서 라벨 오타·의미 손실 | 치환 전 키 목록을 표로 고정하고 화면 단위로 커밋 분리(`N4` 내부 다중 커밋) |
| `R3` | 최근 문서가 CWD 상대 경로로 갈라짐 | §2.1 `PgmlPaths` 위임 강제(`D-S8-1=A`) + 경로 주입 단위 테스트 |
| `R4` | `editor.slint` 속성 폭증으로 빌드 시간·가독성 악화 | `Strings` 단일 구조체(`D-S8-2=A`) |
| `R5` | 패널이 가짜 데이터로 "완성처럼" 보임 | §2.3 — 미구현은 미구현으로 표시. Cloud 는 비활성 명시 |
| `R6` | 로케일 로딩 실패로 UI 라벨 소실 | §2.2 내장 ko 폴백 + 토스트 1회 |
| `R7` | GUI 실동작 미검증 | `S4-8` 승계 유지 — 로케일 전환·Recent 클릭·패널 표시 3항목 추가. 완료 선언은 사용자만(`F4`) |

---

## 5. 비포함(명시적 이관)

| 항목 | 목적지 |
|---|:--:|
| 파일 트리 탐색(Explorer 전체 구현)·Cloud 동기화 실구현 | 범위 외(별도 스프린트) |
| GUI 테스트 하네스(`i-slint-backend-testing`) 도입 | `D-S8-5=A` 로 미채택 |
| `S4-8` GUI 수동 검증 | 사용자 수행(승계) |
| `S6F-B` 중첩 허용 블록 확장 | 원장 `[Carried]` 유지 |
| `pgml-pdf-004` 내장 압축 CJK 폰트 | 원장 `[Carried]` 유지 |
| 파일 후행 개행 규칙 확정(Sprint 1 T6 잔여) | 별도 결정 |
| Phase 6 FormatFlags(ADR-003) 잔여 4건 | 별도 ADR |
