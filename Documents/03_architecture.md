# Phase 3: Architecture & Design

이 문서는 시스템의 주요 아키텍처, 렌더링 전략, UI/UX 디자인 원칙을 정의합니다.

## 주요 문서 링크
- [에디터 전체 아키텍처 설계](file:///home/toptimus47/PGML_Editor/Documents/Editor_Architecture.md)
- [커스텀 렌더러 아키텍처](file:///home/toptimus47/PGML_Editor/Documents/Custom_Renderer_Architecture.md)
- [소프트웨어 개발 문서 (SDD)](file:///home/toptimus47/PGML_Editor/Documents/Software_Development_Document.pdf)
- [UX 구현 원칙](file:///home/toptimus47/PGML_Editor/Documents/UX/UX_ImplementationPrinciple.md)
- [프로토타입 디자인 문서](file:///home/toptimus47/PGML_Editor/Documents/prototype/DESIGN.md)

## 아키텍처 요약
- **UI 패턴**: 하이브리드 WYSIWYG 포커스 & 오토포커스
- **렌더링**: Rust Native (Slint / Skia 백엔드) 방식 적용 (WebView 미사용)
- **성능 최적화**: 뷰포트 기반 DOM 가상화 및 스크롤 스로틀링 (Lazy Loading)
- **PDF 변환**: `printpdf` 기반의 선언적 오퍼레이션 리스트 빌드

## 소스 모듈 구조

| 모듈 경로 | 역할 |
|---|---|
| `src/main.rs` | Slint UI 바인딩 및 콜백 진입점 |
| `src/parser/lexer.rs` | PGML 토크나이저 |
| `src/parser/renderer.rs` | 리치 텍스트 변환 (PGML → Slint 모델) |
| `src/parser/ast.rs` | AST 노드 구조 정의 및 serde 직렬화 |
| `src/config.rs` | 로컬 설정 파일 (.preferences) 로드/저장, OS별 기본 폰트 경로 분기 |
| `src/pdf_exporter.rs` | printpdf 기반 PDF 내보내기 |
| `src/table_handler.rs` | 테이블 렌더링 처리 |

## 로컬 데이터 격리 정책
- 모든 로컬 상태 파일 (예: `.preferences`) 은 `/.local_data/` 디렉터리에 격리 저장됩니다.
- 이 디렉터리는 프로그램 최초 실행 또는 PDF 내보내기 시 자동으로 생성됩니다.

## 폰트 설정 전략
- 폰트 경로 목록은 `/.local_data/.preferences` 파일(JSON 포맷)에서 로드됩니다.
- 최초 실행 시 실행 플랫폼(`target_os`)에 따라 OS별 기본 경로를 자동 주입합니다:
  - **Linux**: NanumGothic, Noto CJK, DejaVu, Liberation
  - **Windows**: 맑은고딕, Arial, Consolas
  - **macOS/iOS**: Apple SD Gothic Neo, Helvetica
- 사용자가 `.preferences` 파일을 수정하여 커스텀 폰트를 지정할 수 있습니다.
