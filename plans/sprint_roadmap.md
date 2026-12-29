# PGML Editor — Sprint 로드맵

> **목적:** 코드 전반 리뷰에서 도출한 누락/보강 요구사항을 Sprint 단위로 묶어, 각 Sprint를 독립적인 `New Task`로 실행할 수 있게 한다.
>
> **전제:** 전역 규칙 준수 — WIP = 1 (각 Sprint 내 태스크는 순차 진행), 완료 시 칸반에서 즉시 제거.
>
> **검증 명령(공통 완료 기준):** `cargo build --workspace && cargo test --workspace && cargo clippy --all-targets` (경고 0, 테스트 전체 통과)

---

## Sprint 개요

| Sprint | 주제 | 성격 | 기존 백로그 연계 |
|:------:|------|------|------------------|
| 1 | 버그 안정화 및 정합성 | P0 버그픽스 | `kt-pdf-001` 일부 연계 |
| 2 | 스펙 검증 및 문서 동기화 | P1 정합성 | — |
| 3 | PDF 파이프라인 정비 | P0/P1 | `pdf-001`, `pdf-002`, `ux-001` |
| 4 | 편집 경험 핵심 | P2 제품 | `perf-001`, `ux-002` |
| 5 | 표현 완성 | P2 제품 | — |
| 6 | 문법 확장 및 불변식 고정 | P3 확장(코어) | — |
| 7 | 문서·설정 I/O 계층 | P3 확장(I/O) | `pgml-pdf-004` 비종속 |
| 8 | UI 표면 완성·언어 정책·UI 게이트 | P3 마감(표면) | — |
| 10 | 원장 정합 + 렌더 결함 마감 | P1 정합성 | `S4-8`(검사 대장) · 원장 트랙(`S9A-1`~`5`) 후속 |

> **Sprint 10 계획:** [`plans/sprint10_ledger_alignment_plan.md`](sprint10_ledger_alignment_plan.md) — 검사 대장 정합(항목 85 → 92) · 판정 기준서 신설 · 레이아웃 수정분 커밋 경계. 항목 상태는 [`plans/project_backlog.md`](project_backlog.md) `Sprint 10` 절이 정본이다.

> **분할 근거(SSOT):** [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md) — 확정 코드 `D8=B`(Rust `tr()` + 로케일 JSON)로
> Sprint 6 규모가 급증해 사용자 허가 하에 Sprint 7·8 로 분할했다. 원 Sprint 6 의 7개 작업군은 3개 축(코어 문법 / I/O 계층 / UI 표면·언어)으로 재배치된다.

### 의존성 그래프

```mermaid
flowchart TD
    S1[Sprint 1 버그 안정화] --> S2[Sprint 2 스펙 검증]
    S1 --> S3[Sprint 3 PDF 파이프라인]
    S3 --> S4[Sprint 4 편집 경험]
    S2 --> S5[Sprint 5 표현 완성]
    S4 --> S5
    S5 --> S6[Sprint 6 문법 확장]
    S6 --> S7[Sprint 7 문서 설정 IO 계층]
    S7 --> S8[Sprint 8 UI 표면 언어 게이트]
    S6 -.픽스처가 직렬화 왕복 기준.-> S7
    S7 -.XDG 경로와 시작 시퀀스 제공.-> S8
    S6 -.indent_level Slint 계약.-> S8
```

> Sprint 2와 Sprint 3은 Sprint 1 완료 후 **병렬** 착수 가능. Sprint 5는 Sprint 2·4 완료 후.
> **Sprint 6 → 7 → 8 은 직렬 의존**이다(중첩 AST → 직렬화기 → 표면·i18n). 상세 의존 표는 분할 계획 §6.

---

## Sprint 1 — 버그 안정화 및 정합성

**목표:** 사용자에게 즉시 노출되는 확정 버그를 제거하여 "열리고, 저장되고, 내보내지는" 최소 동작을 신뢰 가능하게 만든다.

**작업 항목**
- [ ] 시작 문서 경로 정합성 확보 — [`main.rs`](../pgml_editor/src/main.rs:22)의 `Documents/PGML_Specification.PGML`과 실제 저장소 `docs/` 불일치 해결 (경로 통일 + 실패 시 대체 로직). 규칙(`/Documents`) vs 실제(`docs/`) 디렉터리 정책 확정.
- [ ] 파싱 실패 사용자 노출 — [`refresh_model()`](../pgml_editor/src/handlers/mod.rs:52)의 무음 폴백(`unwrap_or_else`)을 상태바/토스트 오류 표시로 전환. 한글 [`ParseError`](../pgml/src/error.rs:13) 메시지 활용.
- [ ] HTML 표 `<caption>` 위치 수정 — [`html_renderer.rs`](../pgml_editor/src/html_renderer.rs:107)에서 `<caption>`을 `<table>` 첫 자식으로 이동.
- [ ] HTML 각주 앵커 정합 — [`html_renderer.rs`](../pgml_editor/src/html_renderer.rs:129)의 각주 `<div>`에 `id="fnN"` 부여, [`<a href="#fnN">`](../pgml_editor/src/html_renderer.rs:169)와 매칭.
- [ ] 링크 태그 처리 정책 — 툴바가 삽입하는 [`[L=...]`](../pgml_editor/src/handlers/mod.rs:157)을 lexer에서 인식하도록 구현하거나, 미지원이면 툴바/문서에서 제거.
- [ ] NodeId 역직렬화 카운터 동기화 — [`NodeId::new()`](../pgml/src/ast.rs:35) 로드 시 최대 ID 이후로 카운터 전진.
- [ ] 개행(CRLF/후행) 정규화 — [`handle_open_file()`](../pgml_editor/src/handlers/file.rs:44)가 `split('\n')`만 사용. CRLF의 `\r` 잔존과 저장 시 후행 개행 처리 규칙 확정.
- [ ] (검증) [`config.rs`](../pgml_editor/src/config.rs:34) rust-analyzer 진단의 실제 오류 여부를 `cargo check`로 확인 후 대응.

**완료 기준**
- 시작 시 문서가 정상 로드되거나 명시적 오류가 표시됨
- HTML 출력이 W3C 표준상 유효(각주 링크 클릭 시 해당 각주로 이동)
- `[L=...]` 입력 시 문법이 정의된 대로 동작
- NodeId 충돌 재현 테스트 통과

---

## Sprint 2 — 스펙 검증 및 문서 동기화

**목표:** "정의만 되고 생성되지 않는" 유령 에러를 제거하거나 실제 검증으로 구현하여 스펙-구현 불일치를 해소한다(SBD/SSOT 정합).

**배경:** [`ParseError`](../pgml/src/error.rs:13)의 `MismatchedCloseTag`, `InvalidColorValue`, `InvalidHeaderLevel`, `MalformedTable`, `UnexpectedEof`는 정의부/테스트에서만 등장하고 실제 생성 코드가 0건.

**작업 항목**
- [ ] 5종 에러 variant 정책 확정 — (A) 검증 구현 또는 (B) 제거 + 문서 정정 중 택일. 결정 근거를 SDD에 기록.
- [ ] 닫는 태그 매칭 검증 — [`apply_close()`](../pgml/src/parser/inline.rs:36)가 불일치 시 `MismatchedCloseTag` 반환(채택 시).
- [ ] 색상/헤더 유효성 검증 — [`parse_color_attr()`](../pgml/src/lexer/mod.rs:509) / `[H7]` 처리에 `InvalidColorValue`·`InvalidHeaderLevel` 적용(채택 시).
- [ ] 표 구조 검증 — 열 수 불일치를 무음 패딩 대신 `MalformedTable` 또는 정책 명시(현행 [`normalize_table_rows()`](../pgml/src/parser/block.rs:194)).
- [ ] 문서 동기화 — [`LANGUAGE_SPEC.md`](../docs/LANGUAGE_SPEC.md:83)(`* ` 리스트, 표 이름 구분자 `:`/`;`, 백틱 이스케이프), [`API.md`](../docs/API.md:94)의 미구현 Feature Flags 정정.
- [ ] 에러 트리거 통합 테스트 추가 — 유령 variant가 발생하지 않도록 회귀 안전망 구축.

**완료 기준**
- 모든 `ParseError` variant가 테스트에서 실제 트리거되거나 제거됨
- 스펙 문서와 파서 동작이 1:1 대응
- `error.rs` 외 정의부에만 존재하는 variant 0건

---

## Sprint 3 — PDF 파이프라인 정비

**목표:** 레거시 PDF 경로를 AST `PdfRenderer`로 일원화하고 인쇄 품질(줄바꿈/표/한글)을 확보한다. (기존 hotfix 보드 통합)

**작업 항목**
- [ ] `pdf-001` PdfRenderer 연동 — [`handle_export_pdf()`](../pgml_editor/src/handlers/file.rs:107)를 [`PdfRenderer`](../pgml_editor/src/pdf_renderer.rs:16) 기반으로 교체, 레거시 [`pdf_exporter.rs`](../pgml_editor/src/pdf_exporter.rs:3) 의존 제거.
- [ ] `pdf-002` 레이아웃 — [`block_to_pdf_lines()`](../pgml_editor/src/pdf_renderer.rs:107)에 단어/음절 경계 자동 래핑 추가, 표를 그리드 좌표 드로잉으로 개편, CJK 폰트 로드 실패 시 토스트 알림.
- [ ] `ux-001` Untitled 저장 유도 — [`handle_save()`](../pgml_editor/src/handlers/file.rs:63) 진입 시 `Untitled.pgml`이면 `handle_save_as()`로 리디렉션.
- [ ] 인라인 서식 반영 — PDF에 Bold/Italic/Color 반영 범위 확정.

**완료 기준**
- PDF 내보내기가 `PdfRenderer` 단일 경로로 동작
- A4 가용폭 초과 텍스트가 잘리지 않음
- 표 열 정렬이 유지되고 한글 폰트가 정상 출력
- `Untitled.pgml` 저장 시 파일 다이얼로그 표시

---

## Sprint 4 — 편집 경험 핵심

**목표:** 편집기의 필수 기능(Undo/Redo, Find/Replace)과 응답성을 확보한다.

**작업 항목**
- [ ] Undo/Redo — [`EditorHandlers`](../pgml_editor/src/handlers/mod.rs:23)에 이력 스택 도입. 라인 편집/분할/병합/태그/테이블 편집 대상. 키바인딩(Ctrl+Z / Ctrl+Shift+Z).
- [ ] Find/Replace — 검색/치환 UI + `raw_lines` 대상 치환 로직.
- [ ] `perf-001` 디바운싱 — [`refresh_model()`](../pgml_editor/src/handlers/mod.rs:49)에 입력 정지 임계(~150ms) 후 재파싱.
- [ ] 네비게이션 최적화 — [`handle_line_navigation()`](../pgml_editor/src/handlers/edit.rs:25)의 이동마다 전량 렌더 제거(캐시/증분).
- [ ] `ux-002` 이탤릭 — [`to_unicode_italic()`](../pgml_editor/src/editor_adapter.rs:153) 제거하고 Slint synthetic oblique 위임.

**완료 기준**
- 주요 편집 동작이 Undo/Redo로 복원됨
- Find/Replace로 문서 내 문구 검색·치환 가능
- 대용량 문서에서 타이핑·방향키 이동 시 체감 렉 제거
- `span.text`가 원본 그대로 유지(데이터 무결성)

---

## Sprint 5 — 표현 완성

**목표:** 파서가 인식하지만 UI에 반영되지 않던 표현 요소를 렌더링하고, 출력 포맷 노출을 완성한다.

**작업 항목**
- [ ] 각주 참조 마커 UI — [`inline_spans_to_span_data()`](../pgml_editor/src/ui_renderer.rs:219)와 [`SpanData`](../pgml/src/span.rs:7)에 각주 참조 전달/필드 추가, 상단첨자 표시.
- [ ] 하이라이트(HL) UI — `SpanData`에 highlight 필드 추가 및 [`PGMLRichLine`](../pgml_editor/ui/editor.slint:53) 반영.
- [ ] 미리보기 줄바꿈 — [`PGMLRichLine`](../pgml_editor/ui/editor.slint:53)의 `HorizontalLayout` 한계 해소(래핑 가능 레이아웃).
- [ ] HTML/Markdown 내보내기 노출 — [`HtmlRenderer`](../pgml_editor/src/html_renderer.rs:29)/[`MarkdownRenderer`](../pgml_editor/src/markdown_renderer.rs:36)를 파일 메뉴 콜백에 연결.
- [ ] Markdown 정확성 — 각주 라벨 매칭([`markdown_renderer.rs`](../pgml_editor/src/markdown_renderer.rs:143)) 및 특수문자 이스케이프.
- [ ] UIRenderer 이중 경로 단일화 — AST-only [`block_to_lines()`](../pgml_editor/src/ui/mod.rs:52)와 raw-aware 경로 병존 정리.

**완료 기준**
- 각주/하이라이트가 네이티브 UI 미리보기에 표시됨
- HTML/Markdown 내보내기가 UI에서 가능
- 긴 문단이 가로 오버플로 없이 줄바꿈됨
- UIRenderer 진입점이 단일화되어 회귀 위험 감소

---

## Sprint 6 — 문법 확장 및 불변식 고정

**목표:** 중첩 목록·인용문을 명세·파서·렌더러 전 구간에서 지원하고, raw 1:1 매핑 불변식을 실제 픽스처로 고정한다. **UX 표면 신설 없음** — 직렬화기·포맷터·XDG·자동 저장·최근 문서·i18n·Slint 자동화는 Sprint 7·8 로 이관.

> **범위 축소 근거:** 원 Sprint 6 는 7개 작업군 단일 스프린트였으나, 확정 코드 `D8=B`(Rust `tr()` + 로케일 JSON)가 UI 배선 전량 변경과 설정 경로 의존을 동반해 규모가 급증했다. 분할 계약 SSOT: [`plans/sprint6_7_8_split_plan.md`](sprint6_7_8_split_plan.md).

**작업 항목**
- [ ] 중첩 목록/인용문 — [`parse_list()`](../pgml/src/parser/block.rs:223) / [`parse_blockquote()`](../pgml/src/parser/block.rs:245) 재귀화 + lexer 들여쓰기 인식(탭 1개 = 1단계 정본, 공백 4개 읽기 관용).
- [ ] 렌더 평탄화 — [`render_list_block()`](../pgml_editor/src/ui/list.rs:19)의 비-Paragraph 자식 폐기 제거, [`list_raw_line_count()`](../pgml_editor/src/ui/list.rs:10) 재귀 계산, `indent_level` → Slint `LineData.indent-level` 전파.
- [ ] `escape_html` 정책 — [`escape_html()`](../pgml/src/span.rs:30) 문자 단위 단일 인코딩 유지 + [`docs/API.md`](../docs/API.md) 명문화(코드 무수정).
- [ ] 테스트 보강 — 실제 PGML 픽스처 확대(XML mockup 은 mock_parser 전용 유지) + "평탄화 순서 = raw 줄 순서" 회귀 테스트.

**완료 기준**
- 중첩 구조가 파싱·렌더링되고 깊이가 `indent_level` 로 전달됨
- 렌더 `Vec<ProcessedLine>` 길이 = 블록 점유 raw 줄 수 (회귀 테스트로 고정)
- 명세 §1.4·§1.5 에 중첩 규칙이 존재하고 파서 동작과 1:1 대응

**이관(비포함):** 직렬화기/포맷터 → Sprint 7 · XDG 설정 경로 → Sprint 7 · 자동 저장/복구 → Sprint 7 · 사이드바·최근문서 → Sprint 8 · i18n → Sprint 8 · Slint 자동화 → Sprint 8 · `S4-8` GUI 수동 검증 → 사용자 수행 유지.

---

## Sprint 7 — 문서·설정 I/O 계층

**목표:** 문서를 다시 쓰고(직렬화) 정규화하며(포맷), 설정·세션을 경로 정책에 따라 안전하게 보관·복구하는 **단일 I/O 계층**을 만든다.

**작업 항목**
- [ ] 경로 모듈 + XDG 이전(`D7=B`) — `.local_data`(캐시·임시) vs XDG(사용자 설정) 경계 확정, 구 경로 마이그레이션, [`config.rs`](../pgml_editor/src/config.rs:22) 개정.
- [ ] `pgml::serializer` 승격(`D4=A`) — 문서 단위 AST→PGML, 표 규칙(탭 정본 G2·셀 수 G3·별칭 보존 G4) 코어 이동, [`try_to_pgml_markup()`](../pgml_editor/src/table_editor.rs:157) 위임화, Sprint 6 픽스처 왕복 테스트.
- [ ] 포맷 명령(`D5=A` 보수적 정규화) — 구조만 정규화·표기 보존, 실행 취소 1스텝.
- [ ] 자동 저장·복구(`D9=A`) — `.local_data/autosave/session.pgml` 주기 스냅샷(디바운스 재사용), 시작 시 "복구/폐기" 프롬프트, 정상 저장·새 문서 시 삭제.
- [ ] `settings-opened` Rust 배선 + 신규 문자열 0 인 메뉴 잔여 항목.

**완료 기준**
- `AST → PGML → AST` 왕복에서 Sprint 6 픽스처의 구조·표기 보존
- 포맷 실행 후 구조만 정규화되고 셀 별칭·탭 구분자는 보존되며 1회 Undo 로 원복
- 설정이 실행 디렉터리와 무관하게 동일하게 읽힘(구 경로 1회 마이그레이션)
- 강제 종료 후 재시작 시 복구 프롬프트 표시, 폐기 선택 시 스냅샷 삭제

---

## Sprint 8 — UI 표면 완성·언어 정책·UI 게이트

**목표:** 사이드바 Placeholder 를 실제 데이터로 채우고, `D8=B` 언어 체계(Rust `tr()` + 로케일 JSON)를 도입해 전 사용자향 문자열을 단일 테이블로 통합하며, Slint 최소 스모크로 표면 회귀를 막는다.

**작업 항목**
- [ ] 최근 문서 저장소(`D6=A`) + Recent 패널 — `.local_data/recent.json`, 열기/저장 시 기록, 목록 클릭으로 열기.
- [ ] 사이드바 잔여 패널(`Explorer`/`Guide`/`Cloud`) 최소 구현.
- [ ] i18n 코어(`D8=B`) — `tr()` + 로케일 JSON 로더, `Strings` 구조체 + `in-out property <Strings>`, `Preferences.language`, 로딩 실패 폴백.
- [ ] 전량 치환 sweep — 사이드바·설정·메뉴·다이얼로그·툴팁을 단일 테이블 경유로 교체, 잔존 영어 검사 통과.
- [ ] Slint 최소 스모크(`D10=A`) — 미리보기·네비게이션 표면 회귀 + 불변식 재확인.

**완료 기준**
- 사이드바 패널이 빈 Placeholder 가 아니라 데이터·동작을 가짐
- ko 로케일에서 사용자향 문자열 100% 한국어, en 전환 동작, 키 누락 시 폴백
- 신규 UI 문자열은 로케일 테이블 경유(하드코딩 0) — 잔존 영어 검사로 강제

---

## 검증 방식 (Sprint별 태스크 시드)

각 Sprint를 `New Task`로 실행할 때 아래 정보를 초기 컨텍스트로 제공한다.

1. Sprint 번호와 목표 (본 문서 해당 섹션)
2. 작업 항목 체크리스트 (그대로 태스크 목록으로 전환)
3. 완료 기준 및 검증 명령
4. 선행 Sprint 완료 여부(의존성)
5. 근거 파일/라인 링크(각 항목에 포함)

> **주의:** 전역 규칙의 WIP=1에 따라, 하나의 Sprint 내에서도 태스크는 순차 처리하고 완료분은 즉시 칸반에서 제거한다.

---

## 부록 — 요구사항 커버리지 매트릭스

리뷰에서 도출한 모든 요구사항(R`n`)이 Sprint에 1:1 할당되었는지 검증한다. (누락 0건 확인)

| ID | 요구사항 | Sprint |
|:--:|----------|:------:|
| R1 | Undo/Redo | 4 |
| R2 | Find/Replace | 4 |
| R3 | 링크(Link) 문법 처리 | 1 |
| R4 | 각주 참조 마커 UI 표시 | 5 |
| R5 | 하이라이트(HL) UI 표시 | 5 |
| R6 | HTML/Markdown 내보내기 UI 노출 | 5 |
| R7 | 사이드바 Placeholder 실제화(최근 문서/설정) | 8 |
| R8 | 메뉴(☰) 동작 구현 | 7·8 |
| R9 | 미리보기 줄바꿈(word wrap) | 5 |
| R10 | 유령 에러 5종 정책(구현/제거) | 2 |
| R11 | 중첩 목록/인용문 파싱 | 6 |
| R12 | 스펙 ↔ 구현 문서 불일치 정정 | 2 |
| R13 | PGML 직렬화기/포맷터 | 7 |
| R14 | escape_html 이중 인코딩 정책 | 6 |
| R15 | 시작 문서 경로 정합성 | 1 |
| R16 | 개행(CRLF/후행) 정규화 | 1 |
| R17 | 파싱 실패 사용자 노출 | 1 |
| R18 | HTML 표 caption 위치 | 1 |
| R19 | HTML 각주 앵커 정합 | 1 |
| R20 | UIRenderer 이중 경로 단일화 | 5 |
| R21 | 네비게이션 전량 재렌더 최적화 | 4 |
| R22 | NodeId 역직렬화 카운터 동기화 | 1 |
| R23 | Markdown 각주/이스케이프 정확성 | 5 |
| R24 | 실제 PGML 픽스처 확대 | 6 |
| R25 | Slint UI 자동화·불변식 회귀 테스트 | 8 |
| R26 | i18n/문구 정책 | 8 |
| R27 | Feature Flags 미구현 정정 | 2 |
| R28 | 자동 저장/크래시 복구 | 7 |
| R29 | 에러 트리거 통합 테스트 | 2 |
| R30 | config.rs 진단 검증 | 1 |
