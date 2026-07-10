# PGML 에디터 전체 아키텍처 설계 (System Architecture)

이 문서는 PGML(Portable Graphics Markup Language) 에디터의 전반적인 시스템 구조, 핵심 컴포넌트 간 상호작용, 데이터 흐름, 그리고 주요 렌더링 전략을 정의하는 종합 아키텍처 가이드입니다.

---

## 1. 시스템 개요 (System Overview)

PGML 에디터는 독자적인 마크업 언어(PGML)를 실시간으로 파싱하고 시각화하는 데스크톱 기반 애플리케이션입니다. 
성능 중심의 **Rust 백엔드**와 크로스 플랫폼 네이티브 UI 프레임워크인 **Slint**를 결합하여, 무거운 웹 뷰(WebView) 없이도 HTML/CSS 수준의 풍부한 텍스트 렌더링을 매우 가볍고 빠르게 수행하는 것을 목표로 합니다.

### 1.1 핵심 설계 원칙
- **WebView Zero**: 네이티브 위젯만을 조합하여 메모리 사용량을 최소화하고 네이티브 수준의 반응성을 확보.
- **하이브리드 WYSIWYG**: 완전한 그래픽 에디터 대신, 사용자가 커서를 둔 '현재 라인(Active Line)'은 평문(Raw Text)으로, 포커스를 벗어난 '비활성 라인(Inactive Lines)'은 렌더링 된 리치 텍스트로 보여주는 하이브리드 UX를 제공.
- **오류 복원력 (Resilience)**: 실시간 타이핑 중 마크업 태그가 일시적으로 깨지더라도 렌더링 상태(예: 표, 텍스트)를 최대한 유지하여 시각적 불편함을 제거.

---

## 2. 코어 컴포넌트 구조 (Core Components)

애플리케이션은 크게 세 가지 계층으로 나뉘며, 각 컴포넌트는 철저히 역할이 분리되어 있습니다.

### 2.1 Backend / 로직 계층 (`src/main.rs`)
애플리케이션의 진입점(Entry Point)이자 두뇌 역할을 합니다.
- **문서 상태 관리**: 전체 문서의 텍스트 원본(Raw Lines)을 보유하며, Slint 프론트엔드와 `ModelRc`를 통해 데이터를 동기화합니다.
- **브릿지 및 콜백 (Controller)**: UI에서 발생하는 이벤트(문자열 편집, 툴바 버튼 클릭, 파일 열기/저장, 라인 분할/병합)를 수신받아 로직을 처리합니다.
- **파일 I/O & 내보내기**: `.pgml` 파일의 저장 및 로드, 그리고 `printpdf` 크레이트를 활용한 PDF 내보내기 로직을 담당합니다.

### 2.2 파서 계층 (`src/parser/lexer.rs`)
PGML 마크업을 구조화된 데이터 모델로 변환하는 계층입니다.
- **어휘 분석 (Tokenization)**: `[B]`, `[TL]`, 색상 태그 등 PGML 고유의 문법을 `Token` Enum 으로 분리합니다.
- **WYSIWYG 복원형 파싱 (Resilient Parsing)**: 에디터에서 표(`[TL]`)나 태그를 편집하는 와중에 괄호가 잠시 지워져도(`TL]`, `[TL`) 표 구조가 파괴되지 않도록 유연하게 파싱합니다.
- **데이터 정제**: 분리된 토큰은 `main.rs`의 `convert_pgml_to_rich_text_by_lines` 함수를 거쳐 UI 렌더링에 최적화된 `ProcessedLine` 구조체 및 `SpanData` 배열로 변환됩니다.

### 2.3 Frontend / UI 계층 (`ui/editor.slint`, `ui/theme.slint`)
선언형 UI 언어인 Slint로 작성된 프레임워크 독립적 뷰(View) 계층입니다.
- **ListView 기반 에디터 캔버스**: 텍스트 에디터 전체를 거대한 하나의 텍스트 에어리어가 아닌, ListView 내부에 라인별로 쌓이는 리스트 컴포넌트로 구현하였습니다.
- **동적 컴포넌트 전환**: 파서가 전달한 `LineData`의 속성(`is-table-start`, `is-code-block` 등)에 따라 적절한 렌더러 컴포넌트를 동적으로 마운트합니다.
- **디자인 시스템 (Theme)**: `theme.slint`에 정의된 색상 토큰(Token)과 폰트 규격을 일관되게 상속받아 사용합니다.

---

## 3. 데이터 흐름 및 상태 관리 (Data Flow)

에디터 내의 모든 상호작용은 **단방향 데이터 흐름(Unidirectional Data Flow)** 을 따릅니다.

1. **User Action**: 사용자가 특정 라인의 `TextInput`을 통해 문자를 입력하거나 툴바를 클릭.
2. **Callback Trigger**: UI(`editor.slint`)에서 Rust(`main.rs`)에 등록된 `on_line_edited` 또는 `on_bold_requested` 콜백 호출.
3. **Model Update**: Rust 백엔드가 `raw_lines` 메모리 버퍼를 업데이트.
4. **Parsing & Sync**: 업데이트된 문맥을 `Lexer`가 다시 파싱하여 `LineData` 배열 재구성.
5. **UI React**: 생성된 `LineData` 배열을 Slint의 `ModelRc`에 주입(`set_row_data`). Slint 내부의 바인딩 시스템에 의해 UI가 자동으로 갱신됨.

```mermaid
graph TD
    UI[Slint UI] -->|on_line_edited| Main[main.rs Callback]
    Main -->|Raw Text| Lexer[lexer.rs Tokenization]
    Lexer -->|Tokens| MainProcess[convert_pgml_to_rich_text]
    MainProcess -->|LineData Array| SlintModel[ModelRc Update]
    SlintModel -->|Auto Binding| UI
```

---

## 4. 커스텀 렌더링 전략 (Custom Rendering Strategy)

HTML 파서 및 내장 리치 텍스트 렌더러가 가지는 한계를 극복하기 위해 다중 분기(Branch) 렌더링 아키텍처를 도입했습니다. 자세한 의사결정 과정은 [Custom Renderer Architecture](file:///home/toptimus47/PGML_Editor/Documents/Custom_Renderer_Architecture.md)를 참조하십시오.

- **표 (PGMLTable)**: `table-rows` 2차원 배열 데이터를 기반으로 격자무늬(Grid)와 교차 배경색이 들어간 표를 네이티브 박스 조합으로 그립니다.
- **코드 블록 (PGMLCodeBlock)**: 전용 배경과 모노스페이스 폰트를 강제하여 렌더링합니다.
- **인라인 리치 텍스트 (PGMLRichLine)**: `SpanData`를 순회하며 `HorizontalLayout` 안에 여러 개의 `Text` 요소를 이어붙여 굵게, 기울임, 색상 등을 부분 적용합니다.

---

## 5. 부가 엔진 및 확장 인프라

### 5.1 PDF 내보내기 엔진 (PDF Export)
- `printpdf` 크레이트를 사용하여 화면에 렌더링 되는 그래픽 요소와 텍스트를 A4 규격의 PDF로 선언적으로 변환합니다.
- 한글 깨짐을 방지하기 위해 로컬 시스템(`/usr/share/fonts/`)의 폰트를 자동 스캔하고 임베드하는 폴백(Fallback) 구조를 내장하고 있습니다.

### 5.2 테스트 및 QA (Testing Infrastructure)
- **TDD 목업**: `tests/mock_parser.rs`를 통해 실제 텍스트 문서가 파서 및 `LineData` 모델로 정확히 변환되는지 격리 테스트(Isolated Test)를 수행합니다.
- UI와 로직이 철저히 분리되어 있어, Slint UI 구동 없이도 로직 및 파싱 무결성을 백엔드 단에서 CI/CD 파이프라인을 통해 검증할 수 있습니다.
