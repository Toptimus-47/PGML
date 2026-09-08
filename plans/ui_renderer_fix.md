# UIRenderer raw_lines-aware 리팩터링 계획

## 문제

AST 기반 UIRenderer가 생성하는 `Vec<ProcessedLine>`의 길이가 `raw_lines`와 불일치.
- Table 블록: raw_lines 4줄 → UIRenderer 3줄 (start + rows + end)
- Paragraph: 빈 줄 제거로 인한 길이 불일치
- 결과: 표가 사라지고 줄이 밀리는 현상

## 해결: UIRenderer.render_with_raw_lines()

### 시그니처

```rust
impl UIRenderer {
    pub fn render_with_raw_lines(
        &self,
        doc: &Document,
        raw_lines: &[String],
    ) -> Vec<ProcessedLine> {
        // 각 raw_line에 정확히 하나의 ProcessedLine 매핑
    }
}
```

### 블록별 처리 로직

각 블록 타입마다 해당 블록이 "소비"하는 raw_lines 범위를 결정하고,
범위 내 각 라인에 대해 ProcessedLine을 생성한다.

#### 1. Heading
- 블록이 1라인 차지
- `raw_lines[raw_idx]`의 raw_text 설정
- header_level, spans 설정
- `raw_idx += 1`

#### 2. Paragraph
- inline span의 SourceSpan.start_line 변화를 감지하여 라인 수 계산
- 소스 라인별로 inline span 그룹화
- 각 그룹을 ProcessedLine으로 변환
- raw_lines 범위 내 각 라인의 raw_text 설정
- `raw_idx += line_count`

#### 3. CodeBlock
- 블록이 1라인 차지 (코드 내용은 code_content에 저장)
- `raw_idx += 1`

#### 4. BlockQuote
- children 수만큼 라인 차지
- 각 child가 1라인
- `raw_idx += children.len()`

#### 5. List
- items 수만큼 라인 차지
- 각 item이 1라인
- `raw_idx += items.len()`

#### 6. Table
- `2 + rows.len()` 라인 차지
  1. `[TL]` / `[TBL]` 라인 → is_table_start=true
  2. 각 데이터 행 → is_table_content=true
  3. `[/TBL]` 라인 → is_table_content=false (end marker)
- `raw_idx += 2 + rows.len()`

#### 7. HorizontalRule
- 블록이 1라인 차지
- `raw_idx += 1`

#### 8. Footnote
- 블록이 1라인 차지
- `raw_idx += 1`

### main.rs 변경

```rust
// Before:
let doc = parse_pgml(&full_text).unwrap_or_default();
let renderer = UIRenderer;
let rich_lines = renderer.render(&doc).unwrap_or_default();
let new_model = editor_adapter::document_to_line_model(raw_lines, &rich_lines);

// After:
let doc = parse_pgml(&full_text).unwrap_or_default();
let renderer = UIRenderer;
let rich_lines = renderer.render_with_raw_lines(&doc, raw_lines); // 길이 일치 보장
let new_model = editor_adapter::document_to_line_model(raw_lines, &rich_lines);
```

### editor_adapter.rs 변경

`document_to_line_model()` 내부의 길이 불일치 처리 로직은 유지하되,
이제 raw_lines와 processed_lines의 길이가 항상 일치하므로
단순화된 경로로 동작한다.

### 영향도

| 파일 | 변경 | 영향 |
|------|------|------|
| `ui_renderer.rs` | render_with_raw_lines() 추가 | 중간 |
| `main.rs` | 2줄 변경 | 작음 |
| `editor_adapter.rs` | 영향 없음 | 없음 |
| `HtmlRenderer` | 영향 없음 | 없음 |
| `MarkdownRenderer` | 영향 없음 | 없음 |
| `PdfRenderer` | 영향 없음 | 없음 |
| 기존 테스트 | 78개 모두 통과 예상 | 없음 |
