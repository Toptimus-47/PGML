# PGML Refactoring Kanban Board

## 📋 To-Do (13 Tasks)

### Phase 1: 기초 아키텍처 (3 Tasks)

- [ ] **[ARCH] AST 데이터 구조 최종 확정 및 구현** (pgml-arch-refactor-001)
  - AST 구조 완전 재작성 (Document, BlockType, InlineSpan)
  - SourceSpan, NodeId 포함
  - Serialize/Deserialize 구현
  - 난이도: 🟢 낮음 | 예상: 2-3시간

- [ ] **[ARCH] 에러 처리 타입 정의** (pgml-arch-refactor-002)
  - ParseError enum (thiserror 사용)
  - RenderError enum
  - 사용자 친화적 에러 메시지
  - 난이도: 🟢 낮음 | 예상: 1-2시간
  - 의존성: pgml-arch-refactor-001

- [ ] **[PARSER] Token 스트림을 AST로 변환하는 Parser 구현** (pgml-arch-refactor-003)
  - Parser struct 구현
  - parse() 함수 (Token[] → Document)
  - 블록별/인라인 파싱 함수들
  - 라인 경계 규칙 구현
  - 난이도: 🔴 높음 | 예상: 6-8시간
  - 의존성: pgml-arch-refactor-001, pgml-arch-refactor-002

### Phase 2: API 및 렌더러 (5 Tasks)

- [ ] **[API] 공개 API 인터페이스 정의** (pgml-arch-refactor-004)
  - src/lib.rs 재작성
  - parse(), render_for_ui(), export_to_*() 공개 함수
  - 타입 공개 설정
  - 난이도: 🟡 중간 | 예상: 2-3시간
  - 의존성: pgml-arch-refactor-003

- [ ] **[RENDERER] UI 렌더러 구현 (AST → ProcessedLine)** (pgml-renderer-ui-001)
  - UIRenderer struct 구현
  - 블록별 렌더링 함수들
  - 인라인 스타일 변환
  - 난이도: 🟡 중간 | 예상: 4-5시간
  - 의존성: pgml-arch-refactor-003, pgml-arch-refactor-004

- [ ] **[RENDERER] PDF 렌더러 개선 (AST 기반)** (pgml-renderer-pdf-001)
  - PdfRenderer struct 구현
  - 헤더 레벨별 크기 조절
  - 테이블/코드블록 구조 인식
  - 난이도: 🟡 중간 | 예상: 4-5시간
  - 의존성: pgml-arch-refactor-003, pgml-arch-refactor-004

- [ ] **[RENDERER] HTML 렌더러 구현 (AST → HTML)** (pgml-renderer-html-001)
  - HtmlRenderer struct 구현
  - HTML 태그 매핑 (h1~h6, table, list 등)
  - 특수 문자 이스케이프
  - 난이도: 🟡 중간 | 예상: 3-4시간
  - 의존성: pgml-arch-refactor-003, pgml-arch-refactor-004

- [ ] **[RENDERER] Markdown 렌더러 구현 (AST → Markdown)** (pgml-renderer-markdown-001)
  - MarkdownRenderer struct 구현
  - Markdown 태그 매핑
  - 지원하지 않는 기능 처리
  - 난이도: 🟡 중간 | 예상: 3-4시간
  - 의존성: pgml-arch-refactor-003, pgml-arch-refactor-004

### Phase 3: 에디터 통합 (2 Tasks)

- [ ] **[EDITOR] UI 어댑터 구현 (Document → Slint 모델)** (pgml-editor-adapter-001)
  - Document ↔ Slint 모델 변환 함수
  - 에디터 상태 관리
  - PGML-Core API 연동
  - 난이도: 🟡 중간 | 예상: 3-4시간
  - 의존성: pgml-renderer-ui-001

- [ ] **[EDITOR] main.rs 리팩토링** (pgml-editor-main-001)
  - 파싱/렌더링 로직 제거
  - UI 콜백 핸들러 유지
  - PGML-Core 의존성 추가
  - 난이도: 🟡 중간 | 예상: 2-3시간
  - 의존성: pgml-editor-adapter-001

### Phase 4: 품질 보증 (3 Tasks)

- [ ] **[TEST] 통합 테스트 작성** (pgml-integration-test-001)
  - 전체 파이프라인 테스트
  - 렌더러별 테스트 (UI, HTML, PDF, Markdown)
  - 에러 처리 테스트
  - tests/fixtures/ 샘플 작성
  - 난이도: 🟡 중간 | 예상: 4-6시간
  - 의존성: pgml-renderer-ui-001, pgml-renderer-html-001, pgml-renderer-pdf-001, pgml-renderer-markdown-001

- [ ] **[DOCS] API 문서 작성** (pgml-docs-api-001)
  - API.md (공개 API 레퍼런스)
  - LANGUAGE_SPEC.md (언어���세)
  - ARCHITECTURE.md (아키텍처)
  - MIGRATION_GUIDE.md (마이그레이션)
  - Rustdoc 주석 추가
  - 난이도: 🟢 낮음 | 예상: 3-4시간
  - 의존성: pgml-arch-refactor-003, pgml-arch-refactor-004, pgml-renderer-ui-001~001

- [ ] **[MAINTENANCE] 레거시 코드 정리 및 최적화** (pgml-maintenance-cleanup-001)
  - 불필요한 코드 제거
  - 의존성 정리
  - 성능 최적화 및 벤치마크
  - Clippy 경고 해결
  - 난이도: 🟢 낮음 | 예상: 2-3시간
  - 의존성: pgml-editor-main-001, pgml-integration-test-001

---

## 🎯 In Progress
(현재 진행 중인 작업 없음)

---

## ✅ Done
(완료된 작업 없음)

---

## 📊 통계
- **Total Tasks**: 13
- **To-Do**: 13
- **In Progress**: 0
- **Done**: 0
- **Progress**: 0%

---

## 🔗 의존성 그래프

```
Phase 1 (기초)
├── pgml-arch-refactor-001 (AST 구조)
│   └── pgml-arch-refactor-002 (에러 처리)
│       └── pgml-arch-refactor-003 (Parser 구현)
│           └── pgml-arch-refactor-004 (공개 API)

Phase 2 (렌더러)
└── pgml-arch-refactor-003 & 004
    ├── pgml-renderer-ui-001 (UI 렌더러)
    ├── pgml-renderer-pdf-001 (PDF 렌더러)
    ├── pgml-renderer-html-001 (HTML 렌더러)
    └── pgml-renderer-markdown-001 (Markdown 렌더러)

Phase 3 (에디터)
├── pgml-renderer-ui-001
│   └── pgml-editor-adapter-001 (UI 어댑터)
│       └── pgml-editor-main-001 (main.rs 리팩토링)

Phase 4 (품질)
├── pgml-renderer-* (모든 렌더러)
│   └── pgml-integration-test-001 (통합 테스트)
├── pgml-arch-refactor-* (모든 아키텍처)
├── pgml-renderer-* (모든 렌더러)
│   └── pgml-docs-api-001 (문서)
└── pgml-editor-main-001 & pgml-integration-test-001
    └── pgml-maintenance-cleanup-001 (정리)
```

---

## 📝 작업 시작 가이드

1. **Phase 1**부터 순차적으로 진행
2. 각 Task의 "의존성" 확인 후 시작
3. Task별 산출물이 명확하게 정의되어 있음
4. 필요시 Task 설명의 "요구사항" 섹션 참고
5. 문제 발생 시 별도 이슈 생성 또는 질문
