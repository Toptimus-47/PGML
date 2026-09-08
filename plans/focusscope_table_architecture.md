# FocusScope 기반 PGMLTable 키보드 내비게이션 아키텍처

## 1. 문제 분석

### 1.1 현재 구조의 취약점

[`ui/components/table.slint`](../ui/components/table.slint:158) 의 셀 포커스 관리 구조:

```slint
for cell_data[col_idx] in row_data.cells : Rectangle {
    // ── [A] 외부 Rectangle의 is-cell-focused (changed 핸들러 포함) ──
    property <bool> is-cell-focused: root.is-active && root.focused-row == row_idx && root.focused-col == col_idx;
    changed is-cell-focused => {
        if (self.is-cell-focused) { cell-input.focus(); }
    }

    // ── 비포커스 프리뷰 ──
    if !self.is-cell-focused : Rectangle { /* spans preview */ }

    // ── [B] input-wrapper의 is-cell-focused (visible 용도) ──
    input-wrapper := Rectangle {
        visible: self.is-cell-focused;  // ← 포커스 해제 시 invisible → TextInput 포커스 상실
        property <bool> is-cell-focused: ...;  // ← 동일 바인딩, 별도 프로퍼티
        
        cell-input := TextInput { ... }
    }
}
```

**문제점:**
1. **2중 `is-cell-focused` 프로퍼티** — 외부 Rectangle과 내부 `input-wrapper`에 동일 이름의 프로퍼티가 중복 선언
2. **`visible` 토글에 의한 포커스 상실** — `input-wrapper`가 `visible: false`가 되면 내부 TextInput이 포커스를 잃고, Slint 기본 포커스 시스템이 개입
3. **Tab/Backtab 기본 포커스 내비게이션과 충돌** — `key-pressed`에서 `return accept`해도, Slint가 이미 기본 포커스 이동을 실행한 후여서 `cell-input.focus()`가 덮어쓰여짐

### 1.2 포커스 상실 시퀀스 (현재)

```
1. 사용자: Shift+Tab 입력
2. cell-input key-pressed: root.focused-col = col_idx + 1
3. focused-col 변경 → is-cell-focused 재평가
4. [A] 외부 is-cell-focused: true → cell-input.focus() 호출
5. [B] input-wrapper.is-cell-focused: true → visible: true
6. 하지만 [4]와 [5] 사이에:
   - 이전 셀의 input-wrapper가 visible: false가 됨
   - 이전 셀 TextInput이 포커스 상실
   - Slint 기본 포커스 시스템이 개입 (Tab/Backtab이므로)
   - 포커스가 예상치 못한 곳으로 이동
7. [4]의 cell-input.focus()가 늦게 실행되어도, 이미 포커스가 깨짐
```

---

## 2. 제안 아키텍처: FocusScope 도입

### 2.1 구조 개요

```
PGMLTable (Rectangle)
├── layout: VerticalLayout
│   ├── FocusScope "table-scope" ← [신규] 모든 키 이벤트 1차 수신
│   │   ├── title-input: TextInput
│   │   ├── for row_data in rows
│   │   │   └── for cell_data in cells
│   │   │       ├── Rectangle (프리뷰)
│   │   │       │   └── ...
│   │   │       └── input-wrapper
│   │   │           └── cell-input: TextInput
│   │   └── plus-input: TextInput
│   └── ...
```

### 2.2 FocusScope 키 핸들러 설계

```slint
table-scope := FocusScope {
    key-pressed(event) => {
        // ── Tab (단독): \t 문자 삽입 → cell-input으로 reject하여 전달 ──
        if (event.text == Key.Tab && !event.modifiers.control && !event.modifiers.shift) {
            return reject;  // TextInput이 처리
        }
        
        // ── Shift+Tab (Backtab): 다음 셀 ──
        if (event.text == Key.Backtab && !event.modifiers.control) {
            if (root.focused-row == -1) {
                // Title에서 Backtab → escape table up
                root.escape-table(-1);
            } else if (root.focused-col < root.rows[root.focused-row].cells.length - 1) {
                root.focused-col = root.focused-col + 1;
            } else if (root.focused-row < root.rows.length - 1) {
                root.focused-row = root.focused-row + 1;
                root.focused-col = 0;
            } else {
                root.escape-table(1);
            }
            return accept;  // 기본 포커스 내비게이션 차단
        }
        
        // ── Ctrl+Shift+Tab (Ctrl+Backtab): 이전 셀 ──
        if (event.text == Key.Backtab && event.modifiers.control) {
            if (root.focused-row == -1) {
                root.escape-table(-1);
            } else if (root.focused-col > 0) {
                root.focused-col = root.focused-col - 1;
            } else if (root.focused-row > 0) {
                root.focused-row = root.focused-row - 1;
                root.focused-col = root.rows[root.focused-row - 1].cells.length - 1;
            } else {
                root.focused-row = -1;
            }
            return accept;
        }
        
        return reject;  // 다른 키: 하위 TextInput으로 전달
    }
    
    // 기존 PGMLTable 내용을 FocusScope 내부에 배치
    // title-input, rows, cells, plus-input 등
}
```

### 2.3 주요 설계 결정

| 결정 | 이유 |
|------|------|
| **Tab = reject** | FocusScope가 Tab을 `reject`하면 하위 TextInput이 Tab 이벤트를 받아 현재의 `cell-tab-inserted` 콜백으로 처리 |
| **Backtab = accept** | FocusScope가 Backtab을 소비하여 Slint 기본 포커스 이동을 차단. 직접 `focused-col`/`focused-row` 조작 |
| **FocusScope 위치** | `layout` (VerticalLayout)의 첫 번째 자식으로 배치, 전체 테이블 내용 감쌈 |
| **`is-cell-focused` 2중 구조 유지** | 기존 `changed` 핸들러 → `cell-input.focus()` 체인은 그래도 유지. FocusScope가 기본 포커스 이동을 차단하므로 이제 정상 동작 |

### 2.4 변경 사항

#### [`ui/components/table.slint`](../ui/components/table.slint:55)

**기존:**
```slint
layout := VerticalLayout {
    padding: Theme.space-md;
    spacing: Theme.space-sm;
    // ... title, rows, plus button ...
}
```

**변경:**
```slint
layout := VerticalLayout {
    padding: Theme.space-md;
    spacing: Theme.space-sm;
    
    table-scope := FocusScope {        // ← [NEW] FocusScope으로 전체 감싸기
        key-pressed(event) => {
            if (event.text == Key.Tab && !event.modifiers.control) {
                return reject;          // Tab → TextInput으로 전달
            }
            if (event.text == Key.Backtab && !event.modifiers.control) {
                // Title에서 Backtab → escape
                if (root.focused-row == -1) {
                    root.escape-table(-1);
                    return accept;
                }
                // 다음 셀/행으로 이동
                if (root.focused-col < root.rows[root.focused-row].cells.length - 1) {
                    root.focused-col += 1;
                } else if (root.focused-row < root.rows.length - 1) {
                    root.focused-row += 1;
                    root.focused-col = 0;
                } else {
                    root.escape-table(1);
                }
                return accept;          // 기본 포커스 이동 차단!
            }
            if (event.text == Key.Backtab && event.modifiers.control) {
                // 이전 셀/행으로 이동
                // ... (생략, accept 반환)
            }
            return reject;
        }
        
        // 기존 내용을 FocusScope 내부로 이동
        HorizontalLayout { /* title */ }
        VerticalLayout { /* rows */ }
        // plus button
    }
}
```

**추가 변경: 셀 `key-pressed` 핸들러에서 Backtab 제거**

Backtab 처리는 FocusScope로 이동했으므로, 각 `cell-input`의 `key-pressed`에서는 Backtab 핸들러를 제거합니다.

---

## 3. 기존 셀 key-pressed 핸들러 변경

[`ui/components/table.slint:235`](../ui/components/table.slint:235) 의 Backtab/Ctrl+Backtab 핸들러 제거:

```slint
// BEFORE (lines 271-280):
// ── Shift+Tab (Backtab): next cell ──
if (event.text == Key.Backtab && !event.modifiers.control) {
    root.focused-col = col_idx + 1;
    return accept;
}
// ── Ctrl+Shift+Tab (Ctrl+Backtab): previous cell ──
if (event.text == Key.Backtab && event.modifiers.control) {
    root.focused-col = col_idx - 1;
    return accept;
}

// AFTER: Backtab 핸들러 완전 제거 (FocusScope에서 처리)
```

---

## 4. 예상 효과

| 문제 | 해결 |
|------|------|
| Backtab 기본 포커스 내비게이션 충돌 | FocusScope가 `accept`하여 Slint 기본 동작 차단 |
| `is-cell-focused` → `cell-input.focus()` 실패 | FocusScope 차단으로 간섭 없음. `changed` 핸들러가 정상 작동 |
| Tab `\t` 삽입 | FocusScope가 `reject` → TextInput으로 전달 → 기존 `cell-tab-inserted` 동작 |
| Title-input Backtab | FocusScope에서 `focused-row == -1` 체크 후 `escape-table(-1)` 호출 |

---

## 5. 구현 Task

| # | Task | 파일 | 설명 |
|---|------|------|------|
| 1 | FocusScope 추가 + Backtab 핸들러 | [`ui/components/table.slint:55`](../ui/components/table.slint:55) | `layout` 내부에 FocusScope로 전체 내용 감싸고 Backtab/Ctrl+Backtab 처리 |
| 2 | 셀 key-pressed Backtab 제거 | [`ui/components/table.slint:271`](../ui/components/table.slint:271) | 셀 TextInput의 Backtab 핸들러 제거 (FocusScope가 대체) |
| 3 | 빌드 및 테스트 | — | `cargo build && cargo test` |
