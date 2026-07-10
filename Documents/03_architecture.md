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
- **렌더링**: Rust Native (Slint) 방식 적용 (WebView 미사용)
- **성능 최적화**: 뷰포트 기반 DOM 가상화 및 스크롤 스로틀링 (Lazy Loading)
- **PDF 변환**: `printpdf` 기반의 선언적 오퍼레이션 리스트 빌드
