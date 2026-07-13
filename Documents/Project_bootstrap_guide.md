# PGML Editor Project Bootstrap Guide

이 가이드는 PGML 에디터 프로젝트의 기술적 의사결정, 주요 API 패턴 및 아키텍처적 인사이트를 기록하여 향후 개발을 돕는 가이드북입니다.

## 1. Slint UI 패턴

### 1) 하이브리드 WYSIWYG 포커스 & 오토포커스
- 편집 중인 라인에만 `TextInput`을 노출하고, 비활성 라인은 파싱된 HTML `Text`로 노출하는 하이브리드 구조를 사용합니다.
- `TextInput`이 노출되는 즉시 입력 포커스를 획득하게 하려면, 슬린트의 `init` 블록을 활용하여 자동으로 `focus()` 메서드를 띄워 줍니다:
  ```slint
  if (idx + 1) == root.current-line : TextInput {
      text: line.raw-text;
      init => { self.focus(); } // 노출 즉시 자동 입력 포커스 획득
      // ...
  }
  ```

### 2) 키보드 인터랙션 가로채기 (`key-pressed`)
- 기본 `TextInput` 입력 흐름을 깨뜨리지 않고 위/아래 방향키, 엔터, 백스페이스를 탐색 목적으로 가로채려면, `key-pressed(event)` 콜백에서 적절한 조건 하에 `accept` 또는 `reject`를 리턴합니다:
  ```slint
  key-pressed(event) => {
      if (event.text == Key.UpArrow) {
          // 탐색 로직 수행
          return accept; // 이벤트 전파 차단
      }
      return reject; // 일반 텍스트 입력 허용
  }
  ```

---

## 2. printpdf v0.10.0 PDF 생성 사양

v0.10.0 에서는 기존의 명령형 그리기 API(`PdfDocument::new(title, width, height, layer)`) 대신, **오퍼레이션(`Op`) 리스트 기반의 선언적 빌드 방식**을 취합니다.

### 1) 문서 생성 및 페이지 묶음 주입
```rust
use printpdf::*;

let mut doc = PdfDocument::new("Document Title");

// 외부 true-type 폰트 바이트 등록
let bytes = std::fs::read(font_path)?;
let parsed_font = ParsedFont::from_bytes(&bytes, 0, &mut Vec::new()).unwrap();
let font_id = doc.add_font(&parsed_font);
let font_handle = ops::PdfFontHandle::External(font_id);

// 페이지와 레이어 그리기용 오퍼레이션(Op) 구성
let mut current_ops = Vec::<Op>::new();
current_ops.push(Op::StartTextSection);
current_ops.push(Op::SetFont {
    font: font_handle.clone(),
    size: Pt(11.0),
});
current_ops.push(Op::SetTextCursor {
    pos: Point::new(margin_left, current_y),
});
current_ops.push(Op::ShowText {
    items: vec![TextItem::Text("Hello World".to_string())],
});
current_ops.push(Op::EndTextSection);

// 페이지 객체화하여 추가
let page = PdfPage::new(Mm(210.0), Mm(297.0), current_ops);
doc.with_pages(vec![page]);

// 파일 디스크 기록
let bytes = doc.save(&PdfSaveOptions::default(), &mut Vec::new());
std::fs::write(target_path, bytes)?;
```

---

## 3. UI/UX 디자인 가이드 준수 (Biophilic Spacing)
- **간격(Spacing)**: 자연스러운 숨통과 여백의 깊이를 확보하기 위해 밋밋한 8px 일원화를 피하고 `space-md: 16px;`, `space-lg: 24px;`, `space-xl: 32px;` 의 단계별 깊이를 준수합니다.
- **그림자(Elevation)**: 비오필릭(Biophilic) 감성에 따라, 회색조 그림자를 지양하고 Calm Green 계열의 파스텔 섀도인 `rgba(163, 204, 163, 0.15)`를 사용합니다.

---

## 4. 렌더링 아키텍처 의사결정 (Slint Native UI)
- **결정 사항**: PGML 에디터의 텍스트 렌더링은 웹 기반(WebView, Tauri 등)으로 전환하지 않고, 현재의 **Rust Native Framework (Slint)** 방식을 유지하되, 고품질 글꼴 표현 및 모바일 하드웨어 가속을 위해 **Skia 렌더링 백엔드**를 전면 적용합니다.
- **채택 사유**:
  - 기존에 구현된 Line-based Hybrid WYSIWYG 제어(방향키 포커스 가로채기, 라인 병합/분할 로직 등) 코드를 보존하고 재활용합니다.
  - 리소스 점유가 적고 가벼운 네이티브 데스크톱 성능의 이점을 챙깁니다.
  - 에디터 가독성을 결정하는 텍스트 렌더링 품질(Subpixel Antialiasing, Text Shaping 등)을 높이기 위해 기본 FemtoVG 대신 산업계 표준인 Skia 엔진을 활성화(Cargo.toml 내 `features = ["renderer-skia"]`)하여 사용합니다.
  - 모바일 타겟 플랫폼의 GPU 하드웨어 가속 최적화와 에너지 효율성 측면에서도 검증된 성능을 보장받을 수 있습니다.
  - HTML 태그 파싱 제약이나 컴포넌트 렌더링의 한계는 Slint의 커스텀 렌더러(예: 4원화 분기 처리) 및 백엔드 파서 강화를 통해 점진적으로 극복하는 방향을 고수합니다.
