# PGML Editor Bug Fix & Feature Enhancement Plan

## 개요

5가지 이슈를 해결하기 위한 단계별 구현 계획. 각 이슈는 독립적이나 Issue 1과 Issue 3은 코드 의존성이 있음.

## 구현 순서 (의존성 기반)

### Phase 1: 핵심 테이블 버그 수정 (Issue 1 → Issue 3)

**의존성:** Issue 3은 Issue 1이 선행되어야 정상 동작

#### Issue 1: `[/TBL]` 태그가 Wysiwyg에서 노출됨

- **파일:** `src/parser/ui_renderer.rs`
- **수정 사항:**
  1. `block_to_lines_with_raw()` 함수 (라인 409): `[/TBL]` 라인 생성 시 `is_table_content: false` → `true` 로 변경
  2. `block_to_lines()` 함수 (라인 741): `[/TBL]` 라인 생성 시 `clean_text: "[/TBL]".to_string()` 유지, `is_table_content: false` → `true` 로 변경
- **효과:** UI 필터링 로직(`ui/editor.slint:497-499`)이 `[/TBL]` 라인을 높이 0px로 설정하여 숨김

#### Issue 3: 테이블 아래/위로 이동 시 테이블 바깥으로 나가지지 않음

- **파일:** `src/editor_handlers.rs`
- **수정 사항:**
  1. `handle_line_navigation()` 함수에서 `is_table_content` 체크 로직 개선
  2. Issue 1 해결 후 `[/TBL]` 라인이 `is_table_content: true`가 되면 네비게이션 루프가 자동으로 이 라인을 건너뜀
  3. 추가 보호 장치: `is_special` 플래그를 가진 라인도 네비게이션에서 스킵하도록 로직 추가
- **파일:** `ui/components/table.slint`
  1. 위쪽 방향(UpArrow) escape 로직도 동일한 이슈가 있는지 확인
  2. `focused-row`가 0(첫 행)일 때 UpArrow → `escape-table(-1)` 호출 확인

### Phase 2: 저장 확인 기능 (Issue 5)

#### Issue 5: 파일 변경 시 저장 여부 묻지 않음

- **파일:** `src/editor_handlers.rs`
- **수정 사항:**
  1. `EditorHandlers` 구조체에 `is_dirty: Rc<RefCell<bool>>` 필드 추가
  2. `handle_line_edited()`, 테이블 수정 콜백 등에서 `is_dirty = true` 설정
  3. `handle_save()`, `handle_save_as()` 성공 시 `is_dirty = false` 설정
  4. `handle_new_document()` 진입 시 `is_dirty` 체크 → 저장 확인 다이얼로그 표시
  5. `handle_open_file()` 진입 시 `is_dirty` 체크 → 저장 확인 다이얼로그 표시
- **파일:** `src/main.rs`
  1. `ui.run()` 이전에 `CloseRequested` 이벤트 핸들러 등록
  2. 핸들러에서 `is_dirty` 체크 → 저장 확인 다이얼로그 표시
- **참고:** `rfd` (Rust File Dialog) 크레이트의 `MessageDialog` 사용 권장

### Phase 3: 테이블 인라인 스팬 지원 (Issue 2)

#### Issue 2: 테이블 인라인 스팬 요소 적용 안됨

- **파일:** `src/parser/ui_renderer.rs`
- **수정 사항:**
  1. `collect_cell_text()` 함수 → `collect_cell_spans()`로 대체: `InlineSpan`의 `text`뿐만 아니라 `attrs`도 포함한 구조 반환
  2. `ProcessedLine` 구조체에 `table_rows_spans` 필드 추가 (또는 기존 `table_rows`를 확장)
  3. Table 핸들러에서 spans 정보를 보존하도록 수정
- **파일:** `src/parser/renderer.rs`
  1. `ProcessedLine` 구조체 수정: `table_rows: Vec<Vec<String>>` → spans 정보를 포함하는 타입으로 변경
- **파일:** `ui/components/table.slint`
  1. `TableRow` 구조체에 spans 정보 필드 추가
  2. 셀 TextInput 위젯을 인라인 스타일을 지원하는 `PGMLRichLine`으로 대체
- **파일:** `src/table_editor.rs`
  1. `TableModel`이 spans 정보를 보존하도록 수정

### Phase 4: SETTINGS UI 패딩 조정 (Issue 4)

#### Issue 4: SETTINGS 화면 테두리가 가운데에 몰려있음

- **파일:** `ui/editor.slint`
- **수정 사항:**
  1. SETTINGS 패널의 `padding: Theme.space-xl * 2` (64px) → `padding: Theme.space-lg` (24px) 또는 `padding: Theme.space-xl` (32px)로 축소
  2. 상하/좌우 패딩을 분리하여 다른 비율 적용 가능 (예: `padding-left/right: Theme.space-xl`, `padding-top/bottom: Theme.space-lg`)

## 파일 변경 요약

| 파일 | Phase | 변경 유형 |
|------|-------|----------|
| `src/parser/ui_renderer.rs` | 1, 3 | 수정 (버그픽스 + 기능추가) |
| `src/editor_handlers.rs` | 1, 2 | 수정 (버그픽스 + 기능추가) |
| `src/main.rs` | 2 | 수정 (기능추가) |
| `src/parser/renderer.rs` | 3 | 수정 (구조체 변경) |
| `ui/editor.slint` | 4 | 수정 (스타일 변경) |
| `ui/components/table.slint` | 3 | 수정 (구조체 + 위젯 변경) |
| `src/table_editor.rs` | 3 | 수정 (기능추가) |

## Phase 5: 코드 리팩토링 (파일 분리)

**근거:** `ui_renderer.rs`(1,199라인) 외에도 500라인을 초과하는 파일이 5개 더 있음.

### 500라인 초과 파일 목록

| # | 파일 | 라인 수 | 카테고리 |
|---|------|---------|---------|
| 1 | `src/parser/ui_renderer.rs` | 1,199 | Parser/UI Renderer |
| 2 | `ui/editor.slint` | 1,194 | UI (메인 에디터) |
| 3 | `src/parser/renderer.rs` | 856 | Parser/Renderer Base |
| 4 | `src/parser/lexer.rs` | 809 | Parser/Lexer |
| 5 | `src/parser/token_parser.rs` | 801 | Parser/Token Parser |
| 6 | `src/editor_handlers.rs` | 567 | Editor/Handlers |

### 리팩토링 제안

#### 1. `src/parser/ui_renderer.rs` (1,199라인) — 최우선
- 블록 타입별 렌더러를 별도 모듈로 분리: `parser/ui/heading.rs`, `parser/ui/table.rs`, `parser/ui/list.rs` 등
- `impl UIRenderer`의 메서드들을 기능별로 그룹화

#### 2. `ui/editor.slint` (1,194라인)
- 재사용 가능한 컴포넌트를 별도 `.slint` 파일로 분리
- 편집 영역(`EditorArea`), 툴바(`Toolbar`), 상태 표시줄(`StatusBar`), 다이얼로그(`Dialogs`) 등
- 현재는 `table.slint`만 분리되어 있고 나머지는 전부 `editor.slint`에 집중

#### 3. `src/parser/renderer.rs` (856라인)
- `SpanData` 관련 구조체/메서드를 별도 `parser/span.rs`로 추출
- `ProcessedLine` 생성 로직을 `parser/line_processor.rs`로 분리

#### 4. `src/parser/lexer.rs` (809라인)
- 토큰화된 각 요소(테이블, 코드블록, 리스트 등)의 처리 로직을 별도 모듈로 분리

#### 5. `src/parser/token_parser.rs` (801라인)
- 문단(Paragraph) 병합, 리스트 병합, 인용문(BlockQuote) 병합 로직을 각각 별도 함수/모듈로 분리

#### 6. `src/editor_handlers.rs` (567라인)
- 파일 작업(저장/열기) 핸들러, 편집(입력/삭제) 핸들러, 테이블 편집 핸들러를 별도 모듈로 분리
