# 표 제목 선언 구분자 확장 설계 (`:`, `;`)

## 1. 개요

현재 표 제목은 `()` 괄호 구문만 지원함 (`[TBL(Title)]`).  
사용자의 요청: `:` (콜론)과 `;` (세미콜론)도 구분자로 지원.

### 지원할 신규 구문

| 구분자 | 예시 |
|--------|------|
| `()` (기존) | `[TBL(Colors)]` |
| `:` (신규) | `[TBL:Colors]` |
| `;` (신규) | `[TBL;Colors]` |

> **정준 형식(Canonical Form)**: 내부 저장 및 출력은 항상 `()` 괄호 형식 사용.  
> `:` / `;` 는 입력 시에만 허용하는 **읽기 전용 별칭**.

---

## 2. 변경 대상 파일

### 2.1. [`src/parser/lexer/mod.rs`](src/parser/lexer/mod.rs) — 핵심 파싱 로직

**현재 코드** (lines 300-311):
```rust
// ── 표(Table) 태그 감지 (라인 시작에서만 유효) ──────────────────────
if is_line_start {
    if upper == "TL" || upper == "TB" || upper == "TBL" || 
       upper.starts_with("TL(") || upper.starts_with("TB(") || upper.starts_with("TBL(") {
        let name = if trimmed.contains('(') && trimmed.ends_with(')') {
            let start_idx = trimmed.find('(').unwrap();
            Some(trimmed[start_idx + 1..trimmed.len() - 1].trim().to_string())
        } else {
            None
        };
        self.position += consumed;
        return Some(Token::TableOpen(name));
    }
    ...
```

**변경 사항**:

1. **조건 확장**: `:`와 `;`로 시작하는 경우도 매칭
   - `upper.starts_with("TL:") || upper.starts_with("TB:") || upper.starts_with("TBL:")`
   - `upper.starts_with("TL;") || upper.starts_with("TB;") || upper.starts_with("TBL;")`

2. **이름 추출 로직 확장**: `:` 또는 `;` 뒤의 텍스트를 추출
   - 공통 헬퍼 함수 `extract_table_name(trimmed: &str) -> Option<String>` 도입
   - `()`: `find('(')` / `rfind(')')` 로 추출
   - `:`: `find(':')` 로 위치 찾고 이후 전체를 이름으로 사용
   - `;`: `find(';')` 로 위치 찾고 이후 전체를 이름으로 사용

---

### 2.2. [`src/table_editor.rs`](src/table_editor.rs) — 편집 모델

**현재 코드** (`from_raw_lines`, lines 22-28):
```rust
let mut title = String::new();
if upper_start.contains('(') && upper_start.contains(')')
    && let Some(start_pos) = start_line.find('(')
        && let Some(end_pos) = start_line.find(')')
            && start_pos < end_pos {
                title = start_line[start_pos + 1..end_pos].to_string();
            }
```

**변경 사항**:
- `()` 뿐만 아니라 `:`, `;` 에서도 제목 추출
- 우선순위: `()` > `:` > `;` (괄호가 가장 우선)

---

### 2.3. [`src/parser/legacy_renderer.rs`](src/parser/legacy_renderer.rs) — 레거시 렌더러

**현재 코드** (line 615):
```rust
let table_start = match &table_name {
    Some(name) if !name.is_empty() => format!("[TBL({})]", name),
    _ => "[TBL]".to_string(),
};
```

**변경 사항**: **없음** (항상 `()` 정준 형식으로 출력하므로 수정 불필요)

---

### 2.4. [`src/handlers/table.rs`](src/handlers/table.rs) — 핸들러

**변경 사항**: **없음**  
(`TableEditViewModel.from_raw_lines`가 개선된 추출 로직을 사용하므로 자동 적용됨)

---

## 3. 추출 우선순위 및 알고리즘

### `extract_table_name(s: &str) -> Option<String>`

```
1. trimmed = s.strip_prefix("TL") or "TB" or "TBL"
2. if trimmed contains '(' and ends with ')':
      extract between () → return
3. else if trimmed contains ':':
      extract after ':' → return
4. else if trimmed contains ';':
      extract after ';' → return
5. else:
      return None
```

---

## 4. 유닛 테스트 추가

### [`src/parser/lexer/mod.rs`](src/parser/lexer/mod.rs) — 테스트 함수 추가

```rust
#[test]
fn test_table_open_tags_with_colon_and_semicolon() {
    let mut lexer = Lexer::new("[TBL:Colors]\n[TBL;Elements]");
    let tokens = lexer.tokenize();
    assert_eq!(tokens[0], Token::TableOpen(Some("Colors".to_string())));
    assert_eq!(tokens[2], Token::TableOpen(Some("Elements".to_string())));
}
```

### [`src/table_editor.rs`](src/table_editor.rs) — 테스트 추가

```rust
#[test]
fn test_from_raw_lines_colon_semicolon() {
    let raw = vec!["[TBL:Colors]".to_string(), "A\tB".to_string(), "[/TBL]".to_string()];
    let model = TableEditViewModel::from_raw_lines(&raw, 0).unwrap();
    assert_eq!(model.title, "Colors");
    
    let raw2 = vec!["[TBL;Elements]".to_string(), "X\tY".to_string(), "[/TBL]".to_string()];
    let model2 = TableEditViewModel::from_raw_lines(&raw2, 0).unwrap();
    assert_eq!(model2.title, "Elements");
}
```

---

## 5. 변경 요약 (Files Changed)

| 파일 | 변경 유형 | 설명 |
|------|----------|------|
| `src/parser/lexer/mod.rs` | ✅ 수정 | 조건 + 추출 로직에 `:`, `;` 추가 |
| `src/table_editor.rs` | ✅ 수정 | `from_raw_lines`에 `:`, `;` 추출 로직 추가 |
| `src/parser/legacy_renderer.rs` | ❌ 불필요 | 이미 정준 형식 `()` 사용 |
| `src/handlers/table.rs` | ❌ 불필요 | 자동 적용 |
| `ui/components/table.slint` | ❌ 불필요 | UI는 title 값만 사용 |
| `ui/editor.slint` | ❌ 불필요 | UI는 title 값만 사용 |

---

## 6. 리스크 및 고려사항

- **역호환성**: 기존 `[TBL(...)]` 구문은 완전히 유지 — 하위 호환성 문제 없음
- **`:` / `;` 충돌**: 태그 내에서만 구분자로 동작하므로 일반 텍스트에 영향 없음
- **출력 형식**: 항상 `[TBL(Title)]` 정준 형식으로 저장 → 다른 에디터와의 호환성 유지
