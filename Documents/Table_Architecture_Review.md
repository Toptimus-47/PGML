# PGML 표(Table) 아키텍처 리뷰 및 개선 제안

## 1. 현재 문제점: 표 제목 편집 불가 현상 원인
현재 표 제목이 편집되지 않는 이유는 `ui/editor.slint` 내 `PGMLTable` 컴포넌트에서 제목이 읽기 전용인 `Text` 위젯으로 하드코딩되어 있기 때문입니다. 
셀(Cell)의 경우 `TextInput`과 `cell-edited` 콜백이 연결되어 있지만, 제목(Title)에 대해서는 편집 및 콜백 로직이 누락되어 있습니다.

## 2. 아키텍처 리뷰: 별도 표 렌더/핸들링 모듈의 필요성
사용자께서 제안하신 **"별도의 표 렌더 및 핸들링 모듈 분리"**는 향후 확장성을 고려할 때 **매우 타당하며 필수적**입니다. 

### 현재 아키텍처의 한계
1. **강한 결합도 (Tight Coupling)**
   - `editor.slint` 파일 안에 에디터 메인 로직과 `PGMLTable` 컴포넌트가 혼재되어 있어(약 1000줄 규모), 추후 표 관련 기능(행/열 추가, 크기 조절 등) 추가 시 유지보수가 급격히 어려워집니다.
2. **백엔드 로직 비대화**
   - `src/main.rs`의 `convert_pgml_to_rich_text_by_lines` 함수 내에서 표 상태(in_table)를 추적하고 데이터를 모으는 로직이 에디터 렌더링 로직과 뒤섞여 있습니다.

### 개선 방향 (모듈화 전략)
별도의 모듈로 분리하여 책임을 명확히 나누는 것을 제안합니다.

1. **UI 계층 분리 (`ui/components/table.slint`)**
   - `editor.slint`에서 `PGMLTable` 및 관련 구조체(`TableRow` 등)를 완전히 분리합니다.
   - 표 제목 편집용 `TextInput` 및 `title-edited` 콜백을 추가합니다.
2. **로직 계층 분리 (`src/table_handler.rs` 또는 유사 모듈)**
   - 표 데이터 수집, 구조 변경(행/열 편집), 그리고 표 텍스트(PGML 마크업) 재생성 로직을 전담하는 모듈을 생성합니다.
   - 메인 로직은 이벤트(예: 셀 수정, 제목 수정)만 델리게이트(Delegate)하고 실제 문자열 조작은 핸들러가 처리하도록 합니다.

## 3. 구현 계획안 (표 제목 편집 기능 포함)

1. **Slint UI 수정**
   - `PGMLTable`의 `Text`를 `TextInput`으로 변경.
   - `title-edited(string)` 콜백 추가 및 `editor.slint`를 거쳐 Rust 백엔드에 전달.
2. **Rust 백엔드 콜백 연결**
   - `on_table_title_edited(line_idx, new_title)` 콜백을 구현.
   - 해당 `line_idx`의 `[TL 기존제목]` 문자열을 `[TL {new_title}]` 형태로 원본 `raw_lines`에서 업데이트.

## 4. 데이터 주도 개발 (Data Driven Development) 원칙 준수 여부 검토

### 4.1. 핵심 원칙: 단일 진실 공급원 (SSOT)
PGML 에디터 아키텍처의 핵심(DDD 원칙)은 모든 상태의 SSOT(Single Source of Truth)를 Rust 백엔드의 `raw_lines` 메모리 버퍼로 유지하고 **단방향 데이터 흐름**을 따르는 것입니다.
(UI 이벤트 -> Rust 로직 -> `raw_lines` 업데이트 -> 파서 재구동 -> UI 바인딩 갱신)

### 4.2. 모듈 분리 시 원칙 준수 평가
`src/table_handler.rs`와 같은 별도 모듈을 도입하더라도 DDD 원칙을 해치지 않습니다. 단, 다음 구조적 규칙을 준수해야 합니다:
1. **무상태성 (Stateless) 유지:** `table_handler.rs` 내부에 독자적인 표 상태(캐시)를 가지지 않아야 합니다.
2. **조작 유틸리티 역할:** 핸들러 모듈은 `raw_lines`를 주입받아 지정된 `line_idx`의 텍스트 원본(Raw Markup)만을 직접 수정하는 순수 헬퍼(Helper) 역할에 국한되어야 합니다.
3. **UI 단방향 바인딩 유지:** `ui/components/table.slint`로 UI를 분리하더라도, 표의 렌더링 데이터는 기존처럼 파서가 생성한 `LineData` 모델에 전적으로 의존하게 됩니다.

**결론:**
제안된 아키텍처 변경은 **Data Driven Development 원칙을 해치지 않으며 완벽히 호환**됩니다. 오히려 복잡한 표 조작 로직을 메인 로직(`main.rs`)에서 분리 격리함으로써, 데이터 처리 흐름의 가독성과 유지보수성을 극대화할 수 있습니다.

---
**의사결정 요청 (Action Required):**
데이터 주도 개발 원칙 준수까지 확인되었습니다. 다음 단계로 어떻게 진행하시겠습니까?
1. **모듈 분리 및 리팩토링 진행 (권장):** UI 컴포넌트(`table.slint`)와 로직(`table_handler.rs`)을 별도 모듈로 분리하고, 제목 편집 기능 및 아키텍처를 전면 개선합니다.
2. **우선 핫픽스 (Hotfix) 적용:** 모듈 분리는 보류하고, 표 제목 편집 기능만 기존 구조(`editor.slint`, `main.rs`)에 빠르게 덧붙입니다.
