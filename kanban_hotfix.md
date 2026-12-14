# PGML Editor Hotfix & Enhancement Kanban Board

> **목표:** 프로젝트 전체 리뷰 후 식별된 PDF 렌더링, CJK 폰트 처리, Unicode Italic 왜곡, 저장 UX 및 타이핑 성능 문제를 단계별 핫픽스를 통해 완벽히 해결하여 배포 가능한 수준의 품질을 확보함.

---

## 📋 Hotfix Tasks 상태판

| ID | Task | 우선순위 | 수정 대상 파일 | 상태 |
| :--- | :--- | :---: | :--- | :---: |
| **pgml-hotfix-pdf-001** | PDF 내보내기 파이프라인 정합성 수정 (PdfRenderer 연동) | **최상** | [file.rs](../pgml_editor/src/handlers/file.rs) | ✅ 완료 (검증됨) |
| **pgml-hotfix-pdf-002** | PDF 렌더링 레이아웃(줄바꿈, 테이블 그리드) 및 CJK 폰트 최적화 | **상** | [pdf_renderer.rs](../pgml_editor/src/pdf_renderer.rs) | ✅ 구현 확인 (A2 실측) |
| **pgml-hotfix-ux-001** | Untitled.pgml 무제 문서 바로 저장 방지 (FileDialog 유도) | **중** | [file.rs](../pgml_editor/src/handlers/file.rs) | ✅ 흡수 완료 → `fs-save-path-001` |
| **pgml-hotfix-ux-002** | Unicode Italic 우회 로직 제거 및 표준 Slint 이탤릭 복원 | **중** | [editor_adapter.rs](../pgml_editor/src/editor_adapter.rs) | ✅ 흡수 완료 → `WS6-2` |
| **pgml-hotfix-perf-001** | 대용량 문서 편집 시 타이핑 렉 방지 최적화 (디바운싱/Dirty Check) | **상** | [handlers/mod.rs](../pgml_editor/src/handlers/mod.rs) | ✅ 흡수 완료 (`S4-3`) |

> ### 🔎 A2 정합성 정정 — 표기가 코드와 불일치였던 4행 (실측 근거)
>
> 이 표의 `📋 To-Do` 표기는 **2026-07-16 시점 리뷰 기준**이며, 이후 스프린트가 항목을 흡수했는데 상태만 갱신되지 않았다. 코드 대조 결과는 아래와 같다.
>
> | 항목 | 실측 근거(파일:기호) | 그때 상태 | 판정 |
> |---|---|---|---|
> | `pdf-002` ①줄바꿈 | [`wrap_text_mm()`](../pgml_editor/src/pdf_renderer.rs:565) + `test_block_to_pdf_lines_wraps_long_paragraph`(절단 없음 단언) | 📋 To-Do | **구현됨** |
> | `pdf-002` ②표 그리드 | `build_table_layout()` (탭 조인 대신 셀 그리드 배치) | 📋 To-Do | **구현됨** |
> | `pdf-002` ③폰트 실패 토스트 | [`FontStatus::FallbackBuiltin`](../pgml_editor/src/pdf_renderer.rs:36) → [`toast.pdf_font_fallback`](../pgml_editor/src/handlers/file.rs:326) 분기 | 📋 To-Do | **구현됨** (`pgml-pdf-004`, 내장 압축 폰트 폴백까지 완료) |
> | `ux-001` | [`document_path`](../pgml_editor/src/handlers/mod.rs:92) 분리 + 저장 시 [`Save As` 유도](../pgml_editor/src/handlers/file.rs:215) (`fs-save-path-001`/WS1) | 🔀 통합 예정 | **흡수 완료** — Untitled 뿐 아니라 "다른 디렉터리 파일 열고 저장"까지 상위 호환으로 해결 |
> | `ux-002` | `to_unicode_italic()` 제거, Slint `font-italic` 직접 사용 (`WS6-2` → ADR-003 `M5`) | 🔀 통합 예정 | **흡수 완료** |
> | `perf-001` | [`DEBOUNCE_MS = 150`](../pgml_editor/src/handlers/mod.rs) + [`request_refresh()`](../pgml_editor/src/handlers/mod.rs:527)·`run_deferred_refresh()` (S4-3) | 📋 To-Do | **흡수 완료** — 임계 150ms 는 테스트(`debounce_threshold_is_150ms`)로 고정 |
>
> **남는 것:** 위 6개 근거 중 "실제 PDF를 열어 줄바꿈·표 그리드를 눈으로 확인"은 자동 검증 범위 밖이다 — `S4-8` GUI 수동 검증으로 승계한다(완료 선언은 사용자만, `F4`).

> ## ⚠️ 보드 정리 기록 (ADR-004 확정 시점)
>
> 이 파일은 **2026-07-16 시점 리뷰를 근거로 작성되어 일부가 이미 낡았다.** 아래와 같이 정리한다.
>
> | 항목 | 판정 | 근거 |
> |---|---|---|
> | `pgml-hotfix-pdf-001` | **이미 완료** | [`file.rs:137`](../pgml_editor/src/handlers/file.rs:137)이 `PdfRenderer`를 사용하고 `pdf_exporter.rs`는 저장소에 존재하지 않는다 |
> | `pgml-hotfix-ux-001` | **더 약한 중복** | Untitled만 막고 "다른 디렉터리 파일을 열고 저장하면 basename에 기록"되는 결함은 남는다. `fs-save-path-001`(WS1)이 상위 호환으로 대체한다 |
> | `pgml-hotfix-ux-002` | **3중 중복** | 본 파일 · [`kanban.md`](kanban.md) Phase 6의 `pgml-formatflags-000` · `WS6-2`가 같은 작업이다. ADR-004 G7로 방향이 확정되어 `WS6-2`로 단일화 |
> | `pgml-hotfix-pdf-002` | **유효** | PDF 줄바꿈·표 그리드·CJK는 별도 영역. 우선순위 P2로 [`kanban.md`](kanban.md) 백로그에 승계 |
> | `pgml-hotfix-perf-001` | **유효** | 타이핑 디바운싱은 미착수. P2로 승계 |
>
> **경로 표기 정정:** 원본 표의 `file:///home/toptimus47/PGML_Editor/src/...` 경로는 `pgml_editor/src/...`가 빠진 낡은 표기였다. 상대 경로로 교체했다.
>
> **실행 보드 단일화:** root [`kanban.md`](kanban.md)를 유일한 실행 보드로 사용한다. 이 파일은 **이력·근거 기록 전용**이며, 신규 태스크는 `kanban.md`에만 등록한다.

---

## 🛠️ Task별 아키텍처 명세 및 작업 내역

### 1. pgml-hotfix-pdf-001: PDF 내보내기 파이프라인 정합성 수정
* **개요:** UI 단의 PDF 내보내기 버튼 클릭 시 레거시 문자열 드로잉 방식 대신, 리팩토링된 AST Parser를 거쳐 `PdfRenderer`를 통해 정식 출력되도록 수정합니다.
* **작업 내용:**
  1. [file.rs](file:///home/toptimus47/PGML_Editor/src/handlers/file.rs#L107-L126)의 `handle_export_pdf` 로직 수정.
  2. `parse_pgml`을 호출하여 AST `Document` 객체를 획득.
  3. `PdfRenderer`를 생성해 `render` 메서드로 PDF 바이너리 바이트 스트림(`Vec<u8>`)을 얻어낸 후, 파일 쓰기 수행.
  4. 레거시 [pdf_exporter.rs](file:///home/toptimus47/PGML_Editor/src/pdf_exporter.rs) 연동 부분 제거 및 의존성 정리.

### 2. pgml-hotfix-pdf-002: PDF 렌더링 레이아웃 및 CJK 폰트 최적화
* **개요:** 인쇄 시 A4 가로폭(170mm 가용폭) 초과 텍스트의 짤림 문제 해결을 위한 자동 줄바꿈 알고리즘을 도입하고, 표의 열 정렬 붕괴 및 한글 깨짐을 수정합니다.
* **작업 내용:**
  1. [pdf_renderer.rs](file:///home/toptimus47/PGML_Editor/src/pdf_renderer.rs)의 `block_to_pdf_lines`에 단어/음절 경계 기반 자동 래핑(Auto Line Wrapping) 함수 작성.
  2. 표 블록을 탭 문자(`\t`) 조인 대신 가상의 그리드 좌표 기반 드로잉 구조로 리팩토링.
  3. 시스템 폰트 로드 실패 시, 한글 깨짐이 우려되는 경우 UI 측에 토스트 알림을 띄우는 이벤트를 바인딩.

### 3. pgml-hotfix-ux-001: Untitled.pgml 바로 저장 방지
* **개요:** 파일 이름이 `Untitled.pgml`인 상태에서 저장 시 윈도우 다이얼로그를 거치지 않아 디렉토리가 오염되는 UX 문제를 해결합니다.
* **작업 내용:**
  1. [file.rs](file:///home/toptimus47/PGML_Editor/src/handlers/file.rs#L63-L79)의 `handle_save` 함수 수정.
  2. 진입 시 `file_name == "Untitled.pgml"` 검사 구문을 추가하고, 참일 경우 자동으로 `self.handle_save_as()`로 리디렉션 처리.

### 4. pgml-hotfix-ux-002: Synthetic Oblique 방식으로 CJK 이탤릭 처리 개선
> **🔗 Phase 6 선행 조건:** [`kanban.md`](kanban.md) Phase 6의 `pgml-formatflags-000`으로 편입
* **개요:** Unicode Mathematical Italic 치환 방식을 폐기하고, 렌더링 레벨에서 수평 shear 변환(Synthetic Oblique)으로 전환하여 한글/CJK 이탤릭을 지원하면서도 데이터 무결성을 유지합니다.
* **작업 내용:**
  1. [editor_adapter.rs](file:///home/toptimus47/PGML_Editor/src/editor_adapter.rs#L25-L44)의 `to_unicode_italic` 함수 및 모든 호출부 제거 → `span.text.clone()`으로 대체.
  2. [editor.slint](file:///home/toptimus47/PGML_Editor/ui/editor.slint#L71)의 `font-italic: span.italic` 속성 유지 — Slint/Skia 백엔드의 synthetic oblique 렌더링에 위임.
  3. [types.slint](file:///home/toptimus47/PGML_Editor/ui/types.slint#L7)의 `italic: bool` 필드에 CJK 처리 방식 주석 문서화.
  4. CJK 폰트 지원을 위해 `font-family-body` fallback 체인(Noto Sans 등) 유지 확인.
  5. **데이터 무결성**: `span.text`는 항상 원본 그대로 Slint에 전달됨.

### 5. pgml-hotfix-perf-001: 대용량 문서 편집 시 타이핑 렉 방지
* **개요:** 사용자의 키 입력이 지속되는 상황에서 매 입력마다 전역 파싱 모델 갱신이 일어나 입력이 밀리는 문제를 방지합니다.
* **작업 내용:**
  1. [mod.rs](file:///home/toptimus47/PGML_Editor/src/handlers/mod.rs#L49-L86)의 `refresh_model()` 호출 단에 비동기 디바운싱(Debounce) 또는 변경 감지 스레드 연동.
  2. 키보드 입력이 멈춘 상태를 임계 시간(약 150ms) 이상 유지했을 때만 무거운 재파싱 작업을 기동하게 처리.
