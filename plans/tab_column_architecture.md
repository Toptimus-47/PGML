# ARCHITECTURE PLAN: Tab-Based Column Alignment & Tab Key Input

## 1. Problem Analysis

### 1.1 Column Count Mismatch

현재 PGML 테이블에서 각 행의 열(컬럼) 개수는 해당 행에 포함된 탭 문자의 개수에 따라 결정된다.  
그러나 행마다 탭 개수가 다를 경우, 테이블의 실제 컬럼 수가 통일되지 않아 렌더링이 깨진다.

**예제:**
```pgml
[TBL]
Header1	Header2	Header3    ← 3 cells
Data1	Data2               ← 2 cells (should be padded to 3)
[/TBL]
```

**현재 동작:**  
두 번째 행은 2개의 셀만 가지며, UI에서 2개 컬럼으로만 표시된다.

**요구 동작:**  
전체 행 중 가장 많은 탭 문자를 가진 행을 기준으로 컬럼 수를 결정하고,  
부족한 행은 빈 셀로 패딩하여 모든 행이 동일한 컬럼 수를 가지도록 한다.

---

### 1.2 Tab Key Input in WYSIWYG Mode

현재 [`ui/editor.slint`](../ui/editor.slint:527) 에서 `TextInput` 가시성 조건:

```slint
if (idx + 1) == root.current-line && (root.table-edit-mode != 0 || (!line.is-table-start && !line.is-table-content)) : TextInput {
```

- **WYSIWYG 모드(0)**에서 테이블 라인이 현재 라인이면 `TextInput`이 **숨겨짐**
- 따라서 테이블 라인에서 Tab 키를 눌러도 탭 문자가 입력되지 않음
- 테이블 컴포넌트(`PGMLTable`) 내부에서는 Tab이 **셀 간 네비게이션**으로 사용됨

---

## 2. Affected Components

| Component | File | Role |
|-----------|------|------|
| `parse_table()` | [`src/parser/token_parser/block.rs:88`](../src/parser/token_parser/block.rs:88) | AST 빌드 시 테이블 행/셀 파싱 |
| `TableEditViewModel::from_raw_lines()` | [`src/table_editor.rs:10`](../src/table_editor.rs:10) | raw_lines에서 테이블 구조를 추출하여 뷰모델 생성 |
| `TableEditViewModel::to_pgml_markup()` | [`src/table_editor.rs:61`](../src/table_editor.rs:61) | 뷰모델 → PGML 마크업 직렬화 |
| `PGMLTable` | [`ui/components/table.slint:4`](../ui/components/table.slint:4) | Slint 테이블 UI 컴포넌트 |
| `EditorCanvas` | [`ui/editor.slint:422`](../ui/editor.slint:422) | 에디터 캔버스, TextInput 가시성 제어 |
| `handle_insert_tab()` | [`src/handlers/edit.rs:58`](../src/handlers/edit.rs:58) | Tab 키 입력 처리 (텍스트에 `\t` 삽입) |
| `render_table_block()` | [`src/parser/ui/table.rs:19`](../src/parser/ui/table.rs:19) | 테이블 블록 → ProcessedLine 변환 |

---

## 3. Data Flow Diagram

```mermaid
flowchart TD
    subgraph "Current Flow"
        A[raw_lines] --> B[Lexer + Parser\nparse_table]
        B --> C[AST\nBlockType::Table]
        C --> D[UIRenderer\nrender_table_block]
        D --> E[editor_adapter\ndocument_to_line_model]
        E --> F[Slint LineData Model]
        F --> G[PGMLTable\nUI Component]
        
        A --> H[TableEditViewModel\nfrom_raw_lines]
        H --> I[to_pgml_markup]
        I --> A
    end
    
    subgraph "Changed Flow"
        B2[parse_table\nNORMALIZE cells] --> C2[AST\nUNIFORM column count]
        H2[from_raw_lines\nFIND MAX TABS → PAD] --> I2[to_pgml_markup\nUNIFORM output]
    end
```

---

## 4. Detailed Architecture

### Feature A: Normalize Column Count by Max Tabs

#### A.1 [`src/parser/token_parser/block.rs`](../src/parser/token_parser/block.rs:88) — `parse_table()` 메서드 수정

**현재:** 각 행을 파싱한 후 바로 AST `TableRow`를 생성한다.  
**변경:** 모든 행을 파싱한 후, 가장 많은 셀을 가진 행을 기준으로 나머지 행들을 패딩한다.

```rust
// After the main parsing loop (after line 183), add:
fn normalize_table_rows(rows: &mut Vec<TableRow>) {
    // Find the maximum number of cells across all rows
    let max_cells = rows.iter().map(|r| r.cells.len()).max().unwrap_or(0);
    
    // Pad rows with fewer cells
    for row in rows.iter_mut() {
        while row.cells.len() < max_cells {
            row.cells.push(TableCell::new(Vec::new()));
        }
    }
}
```

**호출 위치:** `parse_table()` 메서드末尾, `Ok(...)` 반환 직전.

#### A.2 [`src/table_editor.rs`](../src/table_editor.rs:10) — `from_raw_lines()` 메서드 수정

**현재:** 각 행을 탭으로 split하여 그대로 rows에 추가한다.  
**변경:** 모든 행을 파싱한 후, 가장 많은 셀을 가진 행을 기준으로 패딩한다.

```rust
// After the while loop (after line 51), add normalization:
let max_cells = rows.iter().map(|r| r.len()).max().unwrap_or(0);
for row in rows.iter_mut() {
    while row.len() < max_cells {
        row.push(String::new());
    }
}
```

#### A.3 [`src/parser/ui/table.rs`](../src/parser/ui/table.rs:19) — `render_table_block()` 확인

이미 AST 기반으로 동작하므로, AST에서 정규화된 `TableRow.cells`를 그대로 사용한다.  
변경 불필요. 단, `collect_cell_spans()`가 빈 `TableCell`을 안전하게 처리하는지 확인.

#### A.4 [`ui/components/table.slint`](../ui/components/table.slint:139) — 가변 컬럼 렌더링 확인

현재 `for col_idx in row_data.cells`로 순회하므로, 빈 셀이어도 정상 렌더링됨.  
변경 불필요.

### Feature B: Tab Key Input in All Modes

Feature B의 목표는 **테이블 편집 모드(WYSIWYG/Hybrid/Text)에 관계없이 Tab 키로 `\t` 문자를 입력**할 수 있게 하는 것이다.
아래는 세 가지 접근법의 상세 분석이다.

---

#### Approach A — TextInput 항상 표시

**변경:** [`ui/editor.slint:527`](../ui/editor.slint:527) 에서 `TextInput` 가시성 조건을 단순화

```
BEFORE (line 527):
if (idx + 1) == root.current-line
    && (root.table-edit-mode != 0
        || (!line.is-table-start && !line.is-table-content)) : TextInput {

AFTER:
if (idx + 1) == root.current-line : TextInput {
```

**동작:** 현재 라인이면 항상 raw text `TextInput`을 표시. WYSIWYG 모드에서 테이블 라인이어도 `TextInput`이 보임.

| 장점 | 단점 |
|------|------|
| • 변경이 가장 단순함 (한 줄 수정) | • WYSIWYG 모드에서 **raw TextInput**과 **PGMLTable 컴포넌트**가 동시에 보여 UX 혼란 |
| • Tab 키가 언제나 동일하게 동작 | • 테이블 셀을 raw text로만 편집해야 하므로 WYSIWYG 편집 의미가 퇴색됨 |
| | • PGMLTable의 셀 단위 편집 UI가 무의미해짐 |

---

#### Approach B — FocusScope 글로벌 핸들러

**변경:** [`ui/editor.slint:873`](../ui/editor.slint:873) 의 `root-focus FocusScope`에 Tab 핸들러 추가

```slint
root-focus := FocusScope {
    key-pressed(event) => {
        if event.text == Key.Tab {
            root.insert-tab(root.current-line - 1, root.active-cursor-position);
            return accept;
        }
        // Escape/Backspace for settings (existing)
        if sidebar.active-item == 3 && (event.text == Key.Escape || event.text == Key.Backspace) {
            sidebar.active-item = 1;
            return accept;
        }
        return reject;
    }
    // ...
}
```

**동작:** `FocusScope`가 Tab 이벤트를 **가로채서(raw intercept)** raw text에 `\t`를 삽입.
현재 TextInput이 숨겨져 있어도 백엔드의 `handle_insert_tab()`이 실행됨.

| 장점 | 단점 |
|------|------|
| • TextInput 가시성 조건을 변경하지 않음 | • **FocusScope가 테이블 셀 TextInput의 Tab 이벤트보다 먼저 소비**함 |
| • WYSIWYG 테이블 UI 유지 | • `event.text == Key.Tab` 조건이 `PGMLTable` 내부 `key-pressed`보다 우선 실행되어, 셀 간 네비게이션이 완전히 깨짐 |
| | • `FocusScope`의 `key-pressed`는 포커스된 위젯보다 먼저 실행되는 Slint의 이벤트 버블링 특성으로 인해, Tab이 항상 글로벌 핸들러에 먹힘 |
| | • 따라서 테이블 셀 네비게이션을 위해 **별도의 수단(Ctrl+Tab 등)**을 PGMLTable에도 추가해야 함 |

---

#### Approach C (권장) — PGMLTable 셀 key-pressed만 수정

**변경:** [`ui/components/table.slint:233`](../ui/components/table.slint:233) 의 셀 `key-pressed` 핸들러에서 Tab 키 바인딩 변경

**⚠️ 중요:** 기존 코드에서 `Ctrl+Tab`은 **이미 컬럼 추가**에 사용 중이므로,
Ctrl+Tab을 네비게이션 용도로 변경할 수 없음.
대신 **Enter**가 이미 순방향 네비게이션을 담당하고 있음을 활용.

```
Tab (단독)       → 현재 셀에 "\t" 문자 삽입        [신규]
Enter            → 다음 셀/행으로 이동               [기존 유지]
Shift+Tab(Backtab)→ 이전 셀로 이동                  [기존 유지]
Ctrl+Tab         → 컬럼 추가                        [기존 유지]
Ctrl+Enter       → 행 추가                          [기존 유지]
```

구체적인 핸들러 변경:

```slint
// cell-input (라인 ~233)
key-pressed(event) => {
    // [NEW] Tab 단독 → 탭 문자 삽입 (커서 위치에 \t 삽입)
    if (event.text == Key.Tab && !event.modifiers.control && !event.modifiers.shift) {
        let pos = self.cursor-position-byte-offset;
        let left = self.text.substring(0, pos);
        let right = self.text.substring(pos, self.text.length);
        self.text = left + "\t" + right;
        return accept;
    }
    // [UNCHANGED] UpArrow → 이전 행
    if (event.text == Key.UpArrow) { ... }
    // [UNCHANGED] DownArrow / Enter → 다음 행/셀 (Enter는 순방향 네비게이션 유지)
    if (event.text == Key.DownArrow || event.text == Key.Return) { ... }
    // [UNCHANGED] Ctrl+Tab → 컬럼 추가
    // [UNCHANGED] Tab+Ctrl → 다음 셀 (이미 컬럼 추가에 사용 중)
    // [UNCHANGED] Backtab → 이전 셀
    if (event.text == Key.Backtab) { ... }
    // ... existing Enter/Down for navigation stays unchanged ...
}
```

**변경 요약:** 기존 Tab 핸들러 블록 앞에 `\t` 삽입 조건만 추가하고,
기존 Tab의 네비게이션 로직은 **제거** (Enter가 이미 담당).

| 장점 | 단점 |
|------|------|
| • **변경 최소화** — 조건 1개 추가 + 기존 Tab 네비게이션 제거 | • 테이블 셀 내에서만 적용 |
| • **WYSIWYG UI 완전 보존** | • Enter가 순방향 네비게이션임을 사용자가 인지해야 함 |
| • **모든 모드 자동 적용** | |
| • **기존 단축키 충돌 없음** — Ctrl+Tab 컬럼 추가 유지 | |
| • Enter 네비게이션은 대부분의 spreadsheet와 일관됨 | |

---

#### Approach C 잠재적 문제 분석

**문제 1: PGML 셀 내 `\t` 문자로 인한 구조 붕괴 (Critical)**

Tab 문자(`\t`)는 PGML 테이블 문법에서 **컬럼 구분자**로 사용된다.
현재 [`TableEditViewModel::from_raw_lines()`](../src/table_editor.rs:40-47) 는 라인을 `\t`로 split하여 셀을 구분한다:

```rust
let row_cells: Vec<String> = if line.contains('\t') {
    line.split('\t').map(|s| s.to_string()).collect()
}
```

그리고 [`to_pgml_markup()`](../src/table_editor.rs:70) 은 `\t`로 join한다:

```rust
let joined = row.join("\t");
```

**만약 셀 내용에 `\t`가 포함되면:**
1. 사용자가 셀에 `\t` 입력 → 셀 TextInput의 text에 `\t` 포함
2. `cell-edited` 콜백 → `handle_table_cell_edited()` → `TableEditViewModel::edit_cell()`
3. `to_pgml_markup()`에서 `row.join("\t")` → 셀 내부의 `\t`가 **컬럼 구분자로 오인**
4. 다음 `from_raw_lines()` 호출 → `split("\t")`에서 추가 컬럼으로 분할되어 **테이블 구조 붕괴**

**→ 이 문제는 Approach C의 핵심 리스크이며, 반드시 해결되어야 함.**

**해결 방안:** `to_pgml_markup()`에서 셀 내 `\t`를 이스케이프

```rust
// to_pgml_markup() 내부
for cell in row {
    let escaped = cell.replace('\t', "    "); // 탭 → 4 spaces
    escaped_cells.push(escaped);
}
let joined = escaped_cells.join("\t");
```

단, 이는 `from_raw_lines()`의 4-space 분기(`line.contains("    ")`)와 충돌할 수 있음.
따라서 `from_raw_lines()`의 분기 로직도 개선하여 **`\t` 우선 분할 후, 4-space는 차선책으로** 유지.

---

**문제 2: Ctrl+Tab OS 레벨 인터셉트**

일부 Linux 데스크톱 환경(GNOME/KDE)에서 Ctrl+Tab은 **가상 데스크톱 전환** 등으로 사용될 수 있음.
Slint가 `winit` 기반으로 동작할 경우, 애플리케이션이 Ctrl+Tab을 OS보다 먼저 캡처할 수 있지만 환경에 따라 다를 수 있음.

**완화:** `event.modifiers.control` 체크보다 `Key.Backtab`을 우선 활용
(Backtab은 대부분의 환경에서 OS 레벨 인터셉트 없이 애플리케이션에 전달됨)

---

**문제 3: 비테이블 컨텍스트에서 Tab 처리와의 불일치**

Approach C는 **테이블 셀 TextInput**에서만 Tab 동작을 변경한다.
일반 라인(비테이블)의 TextInput은 기존대로 Tab → `handle_insert_tab()` → raw text에 `\t` 삽입.

**분석:** 이는 오히려 **명확한 관심사 분리**로 볼 수 있음.
- 일반 텍스트: Tab = `\t` 삽입 (기존 유지)
- 테이블 셀: Tab = `\t` 삽입 (변경), Ctrl+Tab = 셀 이동 (변경)

UX적으로 일관되며, 각 컨텍스트의 특성을尊重.

---

**문제 4: Hybrid 모드에서의 중복 탭 처리**

Hybrid 모드(1)에서 `PGMLTable`의 셀 TextInput은 다음과 같은 조건으로 표시됨:
```slint
text: (root.table-edit-mode == 1 && root.table-start-line-idx + row_idx + 2 == root.editor-current-line) ? "" : cell_data.text;
```

즉, 현재 편집 라인과 테이블 라인이 일치하면 셀 TextInput을 **비움**(raw TextInput과 중복 방지).
이 경우 Tab 키 이벤트는 **어느 TextInput**에서 처리되는가?

**분석:** Hybrid 모드에서는 `EditorCanvas`의 raw TextInput이 테이블 라인에서도 표시됨
(조건: `table-edit-mode != 0`). 따라서 Tab은 raw TextInput의 `handle_insert_tab()`으로 전달되어
raw text에 `\t`가 삽입됨. PGMLTable 셀 TextInput은 비어있거나 포커스되지 않으므로
**충돌 없음.**

---

#### 문제 요약

| 문제 | 심각도 | 해결 가능 | 해결 방안 |
|------|:------:|:---------:|-----------|
| 1. 셀 내 `\t` 구조 붕괴 | 🔴 Critical | ✅ 가능 | `to_pgml_markup()`에서 `\t` → `    ` 이스케이프 |
| 2. Ctrl+Tab OS 충돌 | 🟡 Medium | ⚠️ 부분적 | `Key.Backtab` 우선 활용 |
| 3. 컨텍스트 불일치 | 🟢 Low | ✅ 해당 없음 | 명확한 관심사 분리 |
| 4. Hybrid 중복 처리 | 🟢 Low | ✅ 해당 없음 | 두 TextInput이 동시 활성화되지 않음 |

**결론:** 문제 1만 확실히 해결하면 Approach C는 안정적으로 동작 가능.

---

## 5. Recommended Approach

### Feature A (Column Normalization)

**Primary approach:** Modify both [`parse_table()`](../src/parser/token_parser/block.rs:88) and [`from_raw_lines()`](../src/table_editor.rs:10) to normalize column counts. This ensures that:

1. **AST 레벨**에서 정규화 → 모든 렌더러가 일관된 컬럼 수를 사용
2. **raw_lines 레벨**에서 정규화 → 편집/저장 시에도 일관성 유지

### Feature B (Tab Key Input)

**Recommended: Approach C** — Modify [`PGMLTable`](../ui/components/table.slint) cell key-pressed handler only.

**세 가지 접근법 비교표:**

| 기준 | A (TextInput 항상 표시) | B (FocusScope 글로벌) | C (PGMLTable 셀만 수정) |
|------|------------------------|----------------------|------------------------|
| 변경 범위 | 1 line | ~6 lines | ~10 lines |
| WYSIWYG UI 보존 | ❌ 깨짐 | ✅ 유지 | ✅ 유지 |
| 테이블 네비게이션 | ✅ 영향 없음 | ❌ 완전히 깨짐 | ✅ Enter/Backtab 유지 |
| Ctrl+Tab 컬럼 추가 | ✅ 영향 없음 | ❌ 충돌 위험 | ✅ 기존 유지 |
| 비테이블 라인 Tab | ✅ 정상 | ✅ 정상 | ✅ 정상 (기존 유지) |

**핵심 발견:** 기존 코드에서 **Ctrl+Tab은 이미 컬럼 추가**에 사용 중이며,
**Enter가 이미 순방향 셀 네비게이션**을 담당하고 있음.

따라서 Approach C에서 Tab을 `\t` 삽입으로 변경해도 네비게이션에 공백이 없음.

**Approach C 선택 이유:**

1. **WYSIWYG 테이블 UI 완전 보존**
2. **변경 최소화** — 기존 Tab 블록 앞에 `\t` 삽입 조건만 추가하고 Tab 네비게이션 로직 제거
3. **기존 단축키 완전 유지** — Ctrl+Tab(컬럼 추가), Backtab(이전 셀), Enter(다음 셀) 모두 그대로
4. **Enter가 순방향 네비게이션 담당** — spreadsheet 앱과 일관된 UX
5. **비테이블 라인 회귀 없음** — 일반 TextInput의 Tab은 기존 `handle_insert_tab()` 유지
6. **모든 모드 자동 적용**

---

## 6. Implementation Tasks

| # | Task | File(s) | Description |
|---|------|---------|-------------|
| 1 | AST table column normalization | [`src/parser/token_parser/block.rs:88`](../src/parser/token_parser/block.rs:88) | `parse_table()` 종료 전 `normalize_table_rows()` 추가 |
| 2 | TableEditViewModel column normalization | [`src/table_editor.rs:10`](../src/table_editor.rs:10) | `from_raw_lines()` while 루프 후 max-cell 패딩 |
| 3 | `to_pgml_markup()` 탭 이스케이프 | [`src/table_editor.rs:70`](../src/table_editor.rs:70) | 셀 내 `\t` → `    ` (4 spaces) 치환 후 `\t` join |
| 4 | PGMLTable 셀 Tab → `\t` 삽입 | [`ui/components/table.slint:233`](../ui/components/table.slint:233) | Tab=`\t`삽입, Enter=다음셀, Backtab=이전셀, Ctrl+Tab=컬럼추가 |
| 5 | 테스트 | — | 빈 행, 단일 셀, 혼합 탭/공백 검증 |

---

## 7. Test Scenarios

### Column Normalization
```
Input:
[TBL]
A	B	C
D	E
[/TBL]

Expected: 3 columns, row 2 = ["D", "E", ""]
```

```
Input:
[TBL]
A	B
C	D	E	F
[/TBL]

Expected: 4 columns, row 1 = ["A", "B", "", ""]
```

### Tab Key Input
```
Scenario: WYSIWYG mode, table cell focused
Press Tab       → inserts "\t" at cursor position  [신규]
Press Enter     → navigates to next cell/row        [기존 유지]
Press Backtab   → navigates to previous cell        [기존 유지]
Press Ctrl+Tab  → adds column                       [기존 유지]
Press Ctrl+Enter→ adds row                          [기존 유지]
```

```
Scenario: Text mode, table line focused
Press Tab → inserts "\t" character at cursor position
(PGMLTable not shown in Text mode, raw TextInput handles Tab)
```

```
Scenario: Non-table line, any mode
Press Tab → inserts "\t" character at cursor position
(handled by EditorCanvas TextInput → handle_insert_tab())
```

---

## 8. Risks & Mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| Column normalization changes existing table behavior | Medium | All changes are backward-compatible; empty-cell padding preserves existing data |
| Ctrl+Tab may conflict with OS window manager | Low | Most Linux WMs use Ctrl+Tab for tab switching; test on target environment |
| Table cell with embedded tabs may confuse parser | Low | Tab is the column delimiter; approach B.3 requires the cell TextInput to treat Tab as literal insertion |
