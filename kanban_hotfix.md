# PGML Editor Hotfix & Enhancement Kanban Board

> **목표:** 프로젝트 전체 리뷰 후 식별된 PDF 렌더링, CJK 폰트 처리, Unicode Italic 왜곡, 저장 UX 및 타이핑 성능 문제를 단계별 핫픽스를 통해 완벽히 해결하여 배포 가능한 수준의 품질을 확보함.

---

## 📋 Hotfix Tasks 상태판

| ID | Task | 우선순위 | 수정 대상 파일 | 상태 |
| :--- | :--- | :---: | :--- | :---: |
| **pgml-hotfix-pdf-001** | PDF 내보내기 파이프라인 정합성 수정 (PdfRenderer 연동) | **최상** | [file.rs](file:///home/toptimus47/PGML_Editor/src/handlers/file.rs) | To-Do 📋 |
| **pgml-hotfix-pdf-002** | PDF 렌더링 레이아웃(줄바꿈, 테이블 그리드) 및 CJK 폰트 최적화 | **상** | [pdf_renderer.rs](file:///home/toptimus47/PGML_Editor/src/pdf_renderer.rs) | To-Do 📋 |
| **pgml-hotfix-ux-001** | Untitled.pgml 무제 문서 바로 저장 방지 (FileDialog 유도) | **중** | [file.rs](file:///home/toptimus47/PGML_Editor/src/handlers/file.rs) | To-Do 📋 |
| **pgml-hotfix-ux-002** | Unicode Italic 우회 로직 제거 및 표준 Slint 이탤릭 복원 | **중** | [editor_adapter.rs](file:///home/toptimus47/PGML_Editor/src/editor_adapter.rs) | To-Do 📋 |
| **pgml-hotfix-perf-001** | 대용량 문서 편집 시 타이핑 렉 방지 최적화 (디바운싱/Dirty Check) | **상** | [mod.rs](file:///home/toptimus47/PGML_Editor/src/handlers/mod.rs) | To-Do 📋 |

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
