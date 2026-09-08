# 리스트/테이블 렌더링 버그 분석 및 수정 계획

## 1. 현재 상황

리스트(`- `, `#. `)와 테이블(`[TL]...[/TL]`) 태그 이후의 텍스트 내용이 화면에 보이지 않음.

## 2. 렌더링 파이프라인

```
raw_lines → Lexer → tokens → Parser → AST(Document) → UIRenderer → ProcessedLine[] → EditorAdapter → LineData[] → Slint UI
```

현재 `editor_handlers.rs:refresh_model()` 에서 이 파이프라인을 통해 렌더링함.

## 3. 근본 원인

### 문제 1: 리스트 — `UIRenderer`가 `spans`를 비워둠

**파일:** [`src/parser/ui_renderer.rs`](../src/parser/ui_renderer.rs:303)

`block_to_lines_with_raw()` 함수의 `BlockType::List` 핸들러 (라인 303~341):

```rust
BlockType::List { ordered, items } => {
    items.iter().enumerate().map(|(i, item)| {
        let text: String = item.children.iter().map(|c| {
            if let BlockType::Paragraph { inline } = &c.kind {
                inline.iter().map(|s| s.text.as_str()).collect::<String>()
            } else { String::new() }
        }).collect();
        ProcessedLine {
            clean_text: text.clone(),
            spans: Vec::new(),   // ← 스팬이 항상 비어 있음!
            is_unordered_list: !ordered,
            is_ordered_list: *ordered,
            ...
        }
    }).collect()
}
```

- `clean_text`는 올바르게 채워지지만, **`spans`가 항상 `Vec::new()`**로 빈 상태
- 같은 파일의 `block_to_lines()` (라인 641~666) 함수도 동일한 문제

**영향:**  
Slint UI의 [`PGMLListLine`](../ui/editor.slint:114) 컴포넌트는 `PGMLRichLine`을 통해 `spans`만 렌더링함.  
`spans`가 비어 있으면 **마커(•, 1.)는 보이지만 텍스트 내용은 보이지 않음.**

```slint
// ui/editor.slint:661
if is-visible && !line.is-blockquote : PGMLListLine {
    marker: line.is-unordered-list ? "•" : line.is-ordered-list ? line.ordered-list-index + "." : "";
    spans: line.spans;  // ← spans가 비어 있으면 내용 렌더링 안 됨
    header-level: 0;
}
```

### 문제 2: 테이블 — 셀 내용의 inline spans 손실

**파일:** [`src/parser/token_parser.rs`](../src/parser/token_parser.rs:306)

`build_table_row()` 함수:

```rust
fn build_table_row(cells: &[String]) -> TableRow {
    let table_cells = cells
        .iter()
        .map(|c| TableCell::new(vec![InlineSpan::new(c.clone())]))
        .collect();
    TableRow::new(table_cells)
}
```

- 셀 내용을 `InlineSpan::new(c.clone())`으로 생성 — **attrs가 항상 비어 있음**
- 테이블 셀 내부의 모든 인라인 스타일(`[B]`, `[I]`, `[C=red]` 등)이 손실됨

**영향:**  
테이블 데이터 자체는 `PGMLTable` 컴포넌트에서 `table_rows`(plain strings)로 표시되므로 **텍스트는 보이지만, 굵게/색상 등 인라인 서식은 완전히 무시됨.**

### 문제 3: `UIRenderer`의 테이블 핸들러 — inline spans 무시

**파일:** [`src/parser/ui_renderer.rs`](../src/parser/ui_renderer.rs:343)

`block_to_lines_with_raw()`의 `BlockType::Table` 핸들러:

```rust
let table_rows: Vec<Vec<String>> = rows
    .iter()
    .map(|r| r.cells.iter().map(collect_cell_text).collect())
    .collect();
```

- `collect_cell_text()`는 `cell.inline.iter().map(|s| s.text.as_str()).collect()` — 텍스트만 추출하고 attrs는 버림
- `block_to_lines()` 함수도 동일한 패턴 사용 (라인 668~741)

## 4. 수정 계획

### Step 1: `UIRenderer`의 List 핸들러 수정 (spanData 변환 추가)

**파일:** `src/parser/ui_renderer.rs`

**`block_to_lines_with_raw()` — List 핸들러** (라인 303~341):
- 현재: `spans: Vec::new()`로 생성
- 수정: 아이템의 child paragraph에서 `InlineSpan` 목록을 추출 → `inline_spans_to_span_data()`로 변환
- `ProcessedLine`의 `spans` 필드에 할당

**`block_to_lines()` — List 핸들러** (라인 641~666):
- 동일한 수정 적용

### Step 2: `token_parser.rs`의 Table 셀 핸들러 수정 (inline 파싱 추가)

**파일:** `src/parser/token_parser.rs`

**`build_table_row()`** (라인 306~312):
- 현재: `TableCell::new(vec![InlineSpan::new(c.clone())])` — attrs 없음
- 수정: 셀 텍스트를 인라인 파싱하여 `InlineSpan` 목록 생성 (기존 `collect_inline_run` 활용)
- 또는 최소한 텍스트 내용이 유지되도록 개선

### Step 3: `UIRenderer`의 Table 핸들러 개선 (셀 spans 보존)

**파일:** `src/parser/ui_renderer.rs`

**`block_to_lines_with_raw()` — Table 핸들러** (라인 343~423):
- 현재: `collect_cell_text()`로 텍스트만 추출
- 수정: 셀 inline 정보를 간직하는 구조로 변경 (또는 `table_rows`에 spans 정보 추가)

**`block_to_lines()` — Table 핸들러** (라인 668~741):
- 동일한 수정 적용

### Step 4: Slint UI 구조 개선 (선택 사항)

**파일:** `ui/editor.slint`

- `PGMLListLine`에서 `spans`가 비어 있을 때 `clean-text`로 fallback 표시하는 로직 추가
- 또는 `PGMLRichLine`이 빈 spans일 때 텍스트를 직접 표시

### Step 5: 테스트 추가

**파일:** `src/parser/ui_renderer.rs` (기존 테스트 확장)

- `test_render_unordered_list`: spans가 비어 있지 않은지 검증
- `test_render_ordered_list`: spans가 비어 있지 않은지 검증
- `test_render_table`: 셀의 inline spans 보존 검증

## 5. 수정 영향 범위

| 수정 사항 | 영향 파일 | 영향 범위 |
|-----------|----------|-----------|
| List spans 추가 | `ui_renderer.rs` | UIRenderer의 list 렌더링만 변경, 다른 렌더러 영향 없음 |
| Table cell inline 파싱 | `token_parser.rs` | AST 구조 변경 가능성, 모든 렌더러에 영향 |
| Table cell spans 보존 | `ui_renderer.rs` | UI 테이블 렌더링만 변경 |
| Slint fallback | `editor.slint` | UI 레이아웃만 변경 |

## 6. 우선순위

1. **List spans 수정** — 가장 간단하고 확실한 버그 (spans만 추가)
2. **Table cell inline 파싱** — token_parser에서 개선 (근본적 해결)
3. **Table cell spans 보존** — UIRenderer에서 개선
4. **Slint fallback** — 안전장치
5. **테스트** — 회귀 방지
