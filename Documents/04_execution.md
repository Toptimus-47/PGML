# Phase 4: Implementation & Execution

이 문서는 실제 구현 과정에서 발생하는 코딩 컨벤션, 핵심 알고리즘, 세부 실행 내역을 기록합니다.

## 주요 문서 링크
- 진행 중인 작업 내역은 [Phase 1의 backlog.md](file:///home/toptimus47/PGML_Editor/Documents/backlog.md)를 참고하세요.

## 구현 지침
- 슬린트 렌더러와 마크다운 파서 간의 무결성 보장
- 각 모듈은 독립적으로 테스트 가능하도록 구현
- 키보드 인터랙션 가로채기(예: 방향키, 엔터, 백스페이스)는 Slint의 콜백을 통해 처리

## 폰트 설정 파일 (.preferences)

### 위치
```
/.local_data/.preferences
```

### 형식 (JSON)
```json
{
  "font_paths": [
    "/usr/share/fonts/truetype/nanum/NanumGothic.ttf",
    "/usr/share/fonts/truetype/nanum/NanumBarunGothic.ttf",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"
  ]
}
```

### 동작 방식
1. 프로그램 최초 실행 또는 PDF 내보내기 시 `/.local_data/.preferences` 파일을 로드합니다.
2. 파일이 없으면 실행 플랫폼에 맞는 기본 경로를 주입하여 자동 생성합니다.
3. 목록의 경로들을 순서대로 탐색하여 실제로 존재하는 첫 번째 폰트 파일을 로드합니다.
4. 모든 경로가 없으면 내장 Helvetica 폰트로 폴백합니다.
5. 사용자는 `font_paths` 배열을 직접 편집하여 커스텀 폰트를 사용하거나 우선순위를 변경할 수 있습니다.

## AST 구조 사용 지침 (src/parser/ast.rs)

- `Document::new(title)` 로 빈 문서 생성
- `AstNode::new(NodeType::Paragraph).with_content("...").with_child(...)` 체이닝으로 트리 구성
- `serde_json::to_string(&doc)` / `serde_json::from_str(&json)` 으로 직렬화/역직렬화
- `NodeId` 는 애플리케이션 생애 주기 내에서 자동 증가하는 고유 ID를 발급합니다.
