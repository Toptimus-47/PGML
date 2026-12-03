# Sprint 1 — 버그 안정화 및 정합성 (구현 스펙)

> **출처:** [`plans/sprint_roadmap.md`](sprint_roadmap.md) Sprint 1
> **성격:** P0 버그픽스 · **WIP = 1** (본 목록은 백로그, 착수 시 1건씩 진행)
> **검증 명령(공통):** `cargo build --workspace && cargo test --workspace && cargo clippy --all-targets`

## 목표
사용자에게 즉시 노출되는 확정 버그를 제거하여 "열리고, 저장되고, 내보내지는" 최소 동작을 신뢰 가능하게 만든다.

---

## 승인된 정책 결정 (사용자 확정)

| 항목 | 결정 |
|------|------|
| 문서 디렉터리 SSOT | `Documents/` = 규칙상 SSOT(런타임/시작 문서). `docs/` = 커밋되는 API·아키텍처 문서 전용으로 병기. |
| 시작 문서 로딩 | `Documents/PGML_Specification.PGML` 우선 로드. 실패 시 **커밋된 대체 문서로 폴백 + 토스트 경고**. 무음 빈 문서 금지. |
| `[L=...]` 링크 태그 | 스펙 문법 부재 → **툴바에서 제거**하고 "미지원"을 코드/문서에 명시. (lexer 미구현 유지) |
| 파싱 실패 노출 | 기존 **토스트 채널**(`set_toast_message` / `set_show_toast`)로 표시. 한글 `ParseError` 메시지 활용. |

---

## 작업 항목 상세

### T1. `config.rs` rust-analyzer 진단 검증
- **파일:** [`pgml_editor/src/config.rs`](../pgml_editor/src/config.rs)
- **내용:** 로드맵이 언급한 진단이 실제 컴파일 오류인지 `cargo check --workspace`로 확인. 오류가 아니면 코드 변경 없이 종결(오탐 기록).
- **완료 기준:** `cargo check` 경고/오류 0 또는 실제 수정 반영.

### T2. 정책 SDD 확정·기록
- **파일:** `Documents/` 하위 SDD(규칙: 문서는 `/Documents` 관리) + 필요 시 [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md)에 디렉터리 정책 1줄 병기.
- **내용:** 위 "승인된 정책 결정" 표를 SDD에 기록(SBD/SSOT). `[L=...]` 미지원 사실 명문화.
- **완료 기준:** 정책 문서 1곳에 기록되어 후속 스프린트가 단일 출처 참조 가능.

### T3. `NodeId` 역직렬화 카운터 동기화
- **파일:** [`pgml/src/ast.rs`](../pgml/src/ast.rs:31) (`NodeId`)
- **내용:** 현재 [`NodeId::new()`](../pgml/src/ast.rs:35)의 `static COUNTER`가 역직렬화 경로에서 전진하지 않아, JSON 로드 후 신규 노드가 기존 ID와 충돌 가능.
  - **권장 구현:** `NodeId`의 `Deserialize`를 수동 구현하여 로드 값에 대해 `COUNTER.fetch_max(value, SeqCst)` 수행. (`Serialize`는 u64 그대로, `#[serde(transparent)]` 의미 유지)
  - **대안:** `Document`에 `sync_ids()`를 두고 로드 직후 호출.
- **완료 기준:** "역직렬화 후 신규 `NodeId::new()`가 기존 최대값보다 큼" 테스트 통과.

### T4. 개행(CRLF/후행) 정규화
- **파일:** [`pgml_editor/src/handlers/file.rs`](../pgml_editor/src/handlers/file.rs:44) (`handle_open_file`), 저장 경로 [`handle_save()`](../pgml_editor/src/handlers/file.rs:63)/[`handle_save_as()`](../pgml_editor/src/handlers/file.rs:81)
- **내용:** `content.split('\n')`는 CRLF에서 `\r`를 잔존시킴.
  - 열기: `content.replace("\r\n", "\n").replace('\r', "\n")` 후 `split('\n')`.
  - 저장: `raw_lines.join("\n")` 유지(후행 개행 유무는 `split/join` 왕복으로 보존됨 — 강제 추가하지 않음).
- **완료 기준:** CRLF 파일 열기→저장 라운드트립 시 `\r` 부재 및 후행 개행 보존 테스트 통과.

### T5. HTML 표 `<caption>` 위치 수정
- **파일:** [`pgml_editor/src/html_renderer.rs`](../pgml_editor/src/html_renderer.rs:104)
- **내용:** 현재 `<caption>`이 [`<table>`](../pgml_editor/src/html_renderer.rs:109) **바깥(앞)** 에 출력됨 → `<table>`의 **첫 자식**으로 이동(W3C 유효).
- **완료 기준:** 표 이름이 있을 때 출력이 `<table>\n<caption>…</caption>` 순서가 되는 테스트 통과.

### T6. HTML 각주 앵커 정합
- **파일:** [`pgml_editor/src/html_renderer.rs`](../pgml_editor/src/html_renderer.rs:124)
- **내용:** 본문 참조는 [`<a href="#fn{idx}">`](../pgml_editor/src/html_renderer.rs:169) 인데 각주 블록 `<div class="footnote">`에는 `id`가 없어 클릭 시 이동 불가.
  - 파서가 각주에 부여하는 인덱스는 **문서 순서 기준 1-based**([`inline.rs:158`](../pgml/src/parser/inline.rs:158) `self.footnotes.len() + 1`).
  - 렌더 시 각주 순번 카운터(1-based)를 재귀에 전달하여 `<div class="footnote" id="fn{n}">` 생성.
- **완료 기준:** 각주 참조 클릭 시 해당 각주로 이동(앵커 id와 `href` 일치) 테스트 통과.

### T7. `[L=...]` 툴바 제거 + 미지원 명시
- **파일:** [`pgml_editor/src/handlers/mod.rs`](../pgml_editor/src/handlers/mod.rs:155) (`on_link_requested`), 관련 UI 버튼
- **내용:** [`apply_tag("[L=https://]", "[/TC]")`](../pgml_editor/src/handlers/mod.rs:157) 콜백 제거(또는 비활성). [`SpanAttr::Link`](../pgml/src/lexer/mod.rs:24)의 "예약/미지원" 주석과 문서 서술 일치화.
- **완료 기준:** 툴바에서 링크 삽입이 사라지고, 코드·문서 모두 "미지원"으로 일관.

### T8. 파싱 실패 토스트 노출
- **파일:** [`pgml_editor/src/handlers/mod.rs`](../pgml_editor/src/handlers/mod.rs:52) (`refresh_model`), [`pgml_editor/src/handlers/edit.rs`](../pgml_editor/src/handlers/edit.rs:32) (`handle_line_navigation`)
- **내용:** `parse_pgml(...).unwrap_or_else(...)` 무음 폴백을 `match`로 바꿔 `Err(e)` 시 `e.to_string()`(한글) 토스트 표시. 렌더는 빈 문서 폴백을 유지(에디터는 계속 동작).
- **완료 기준:** 잘못된 PGML 입력 시 한글 오류 토스트가 표시되고 편집은 지속.

### T9. 시작 문서 경로 정합성
- **파일:** [`pgml_editor/src/main.rs`](../pgml_editor/src/main.rs:21)
- **내용:** `Documents/PGML_Specification.PGML`(`Documents/`는 [`.gitignore`](../.gitignore:43) 대상 → 신규 클론에서 부재) 로드 실패 시 커밋된 대체 문서로 폴백.
  - **권장:** 커밋 대상 `pgml_editor/assets/welcome.pgml` 신규 + `include_str!` 임베드(항상 가용). 대안으로 기존 커밋 fixture [`sample_comprehensive.pgml`](../pgml_editor/tests/fixtures/sample_comprehensive.pgml) 사용.
  - 폴백 발생 시 토스트로 "기본 문서로 시작" 알림.
- **완료 기준:** `Documents/` 부재 환경에서도 빈 화면이 아니라 유효한 기본 문서 + 안내 토스트로 시작.

### T10. Sprint 1 회귀 테스트
- **내용:** T3(NodeId 충돌), T4(CRLF 라운드트립), T5(caption 순서), T6(각주 앵커 id/href), T9(폴백) 각각 최소 1개 테스트.
- **완료 기준:** 신규 테스트 전부 통과, 기존 스위트 무회귀.

### T11. 워크스페이스 검증 + 칸반 동기화
- **내용:** 검증 명령 3종 실행(경고 0/테스트 전체 통과). 완료 항목은 [`kanban.md`](../kanban.md)에서 **즉시 제거**(Vaporization), 정책 확정 내용은 SDD 반영.
- **완료 기준:** `cargo build/test/clippy --workspace` 전구간 통과.

---

## 완료 기준 (Sprint 종합)
- 시작 시 문서가 정상 로드되거나 명시적(토스트) 알림이 표시됨
- HTML 출력이 표준상 유효(caption 위치, 각주 앵커 클릭 이동)
- `[L=...]`가 지원되지 않음을 툴바/문서/코드가 일관되게 표현
- `NodeId` 충돌 재현 테스트 통과, CRLF 라운드트립 무결

## 리스크 / 엣지
- `NodeId` 커스텀 `Deserialize`는 `fetch_max` 순서 보장(SeqCst) 필요.
- 폴백 임베드 문서는 PGML 문법이어야 렌더러가 크래시하지 않음(픽스처 검증 필수).
- 각주 앵커는 "문서 순서 = 파서 인덱스" 불변식에 의존 → 파서가 각주를 순서대로 append하는지 테스트로 고정.
- 토스트 남발 방지: `refresh_model`은 타이핑마다 호출될 수 있으므로 **직전 상태 대비 오류 전이(성공→실패, 메시지 변경) 시에만** 표시.

---

## 실행 결과 (Sprint 1 — 완료)

| # | 항목 | 결과 | 근거 |
|---|------|:----:|------|
| T1 | config.rs 진단 검증 | ✅ 오탐 | `cargo check --workspace` exit 0 → 코드 변경 없음 |
| T2 | 정책 SDD 기록 | ✅ | [`Documents/SDD_Sprint1_Stabilization.md`](../Documents/SDD_Sprint1_Stabilization.md), [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md) |
| T3 | NodeId 카운터 동기화 | ✅ | [`ast.rs`](../pgml/src/ast.rs) 수동 `Deserialize`(`fetch_max`) + 회귀 테스트 |
| T4 | 개행 정규화 | ✅ | `normalize_newlines()` + [`handle_open_file`](../pgml_editor/src/handlers/file.rs) + 라운드트립 테스트 |
| T5 | HTML caption 위치 | ✅ | [`html_renderer.rs`](../pgml_editor/src/html_renderer.rs) — `<table>` 첫 자식 + 테스트 |
| T6 | HTML 각주 앵커 | ✅ | [`html_renderer.rs`](../pgml_editor/src/html_renderer.rs) `id="fnN"` + 테스트 |
| T7 | 링크 미지원 | ✅ | 툴바/콜백 제거, 브레드크럼 주석 |
| T8 | 파싱 오류 토스트 | ✅ | `notify_parse_error`/`clear_parse_error`(중복 억제) |
| T9 | 시작 문서 폴백 | ✅ | [`assets/welcome.pgml`](../pgml_editor/assets/welcome.pgml) + [`main.rs`](../pgml_editor/src/main.rs) + 파싱 테스트 |
| T10 | 회귀 테스트 | ✅ | 신규 6종(NodeId 1 · CRLF 2 · HTML 2 · 폴백 1); pgml 53 + pgml_editor 41 + 통합 9 + mock 3 통과 |
| T11 | 검증/칸반 | ✅ | `build/test/clippy --workspace` 전구간 통과(경고 0) |

**최종 검증:** `cargo build --workspace && cargo test --workspace && cargo clippy --workspace --all-targets` → 전부 성공, 경고 0.
