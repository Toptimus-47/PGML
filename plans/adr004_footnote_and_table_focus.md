# ADR-004 — 각주 표시 모델(B안) · 각주 상호작용 · 빈 표 포커스

> **상태:** 2026-12-30 제안 — 사용자 승인 대기
> **요청(사용자):** ① 빈 표에 커서가 들어가지 않는다 ② 각주 번호는 **위첨자**로 ③ 위첨자를 **클릭하면 각주 위치로 이동**, **호버하면 각주 내용** 표시
> **결정 방향(사용자 확인):** **B안 — 마커는 위첨자 숫자만, 본문은 각주 섹션으로**

## 1. 현황 (실측)

| 항목 | 현재 구현 | 근거 |
|---|---|---|
| 마커 | `text == ""` + `footnote > 0` 스팬을 **`"[n]"`(대괄호 포함)** 으로 10px·`y: -2px` 근사 상단첨자 | [`editor.slint`](../pgml_editor/ui/editor.slint:97) · [`table.slint`](../pgml_editor/ui/components/table.slint:248) |
| 각주 본문 | 참조 위치에 **인라인 삽입**(A안) — `attach_footnote_bodies` 가 `" " + 본문` 스팬을 추가 | [`ui_renderer.rs`](../pgml_editor/src/ui_renderer.rs:178) |
| 각주 블록 라인 | `[fn]`/`[fn 라벨] body` 1줄로 **이미 렌더**된다 | [`misc.rs`](../pgml_editor/src/ui/misc.rs:59) · [`ui/mod.rs`](../pgml_editor/src/ui/mod.rs:36) |
| 클릭/호버 | **없음** — 마커에 `TouchArea`·호버 상태 없음 | 검색 결과 0건 |
| 빈 표 | `rows.len() == 0` 이면 `[TL]`·`[/TBL]` 2줄만 생기고 `PGMLTable` 에 그릴 행이 없다 → 셀 `TouchArea` 0개. WYSIWYG(모드 0)에서는 표 라인의 `TextInput` 이 숨겨진다 → **포커스 가능 요소 0개** | [`ui/table.rs`](../pgml_editor/src/ui/table.rs:13) · [`editor.slint`](../pgml_editor/ui/editor.slint:1018) |

**문제의 핵심:** 본문이 참조 위치에 이미 있으므로(인라인) "이동할 각주 위치" 가 없다. 또한 본문이 참조 위치 + 각주 블록 라인 **두 곳에 중복**된다.

## 2. 결정

| ID | 결정 | 근거 |
|:--:|---|---|
| `D1` | **B안 전환** — `attach_footnote_bodies` 삭제. `SpanData.footnote` 는 **마커 스팬 전용**. 본문 정본은 각주 블록 라인 하나 | 중복 제거. 클릭·호버의 대상이 생긴다 |
| `D2` | 마커 텍스트 = **숫자만**(`n`), 대괄호 제거. `font-size: Theme.font-size-footnote`(10px) + `y: -2px` 근사 상단첨자 유지. 폭 예약 16px → 10px | Slint 에 superscript 가 없다 — 기존 근사 기법이 이미 Theme 토큰화돼 있다(S5-5). HTML 렌더러도 `<sup>` 을 쓴다(동일 의도) |
| `D3` | 마커를 **클릭하면 각주 블록 라인으로 이동**. Slint 는 `footnote-activated(int line_idx)` 를 발신하고 Rust 가 그 라인으로 포커스를 옮긴다 | 라인 인덱스의 정본은 Rust. 검색 이동·탐색기 이동이 쓰는 기존 라인 포커스 경로를 재사용한다(이동 구현 2벌 금지) |
| `D4` | 마커 **호버 시 각주 내용 툴팁**. Rust 가 렌더 시점에 `footnotes: [{number, text, line}]` 모델을 푸시하고, Slint 는 `number - 1` 인덱스로 조회해 오버레이 카드를 그린다 | 호버마다 Rust 왕복 콜백을 만들지 않는다(이벤트 폭주 방지). 모델은 파생 데이터이므로 정본은 여전히 Rust |
| `D5` | 각주 블록 라인은 **`N.` 번호 접두**를 붙인다(마커 번호와 동일) | 이동 목적지가 "몇 번 각주인지" 화면에서 확인돼야 한다 |
| `D6` | **빈 표(WYSIWYG)**: `PGMLTable` 에 `rows.length == 0` 빈 상태(안내 + ＋ 버튼)를 두고, 클릭 시 **기존 `row-added` 경로**로 첫 행을 만든 뒤 `focused-row=0, focused-col=0` 으로 포커스한다. **자동 삽입 금지** | 문서 내용을 사용자 조작 없이 바꾸지 않는다. 행 추가 경로가 이미 있으므로 새 코드 경로를 만들지 않는다 |

### 기각한 대안
- **A안 유지 + 클릭/호버**: 인라인 본문이 마커 바로 뒤에 있어 "이동" 이 무의미하고 중복이 남는다.
- **빈 표에서 자동으로 첫 행 생성**: 사용자가 표를 만든 직후가 아닌 임의 시점에 문서가 바뀐다.
- **빈 표를 텍스트 모드로 강제 전환**: 모드 전환은 사용자 설정(`table-edit-mode`)이며 편집 동작이 설정을 바꾸면 예측 불가능해진다.

## 3. 표면 계약 (변경점)

| 계약 | 변경 |
|---|---|
| `SpanData.footnote` | 의미가 **마커 전용**으로 좁아진다(본문 스팬 부산물 제거) |
| Slint 마커 조건 | `run.footnote > 0 && run.text == ""` → **`run.footnote > 0`** (두 분기 통합, 소비처 4곳: editor 2 · table 2) |
| 마커 표시 문자열 | `"[" + n + "]"` → **`n`** |
| 새 콜백 | `footnote-activated(int line_idx)` (MainWindow → Rust) |
| 새 모델 속성 | `footnotes: [FootnoteItem]` — `FootnoteItem { number: int, text: string, line: int }` |
| 새 렌더 결과 | `RenderOutput { lines, footnotes }` — 기존 `render_with_raw_lines` 는 `lines` 만 돌려주는 래퍼로 유지(시그니처 보존) |
| 빈 표 신호 | Slint 는 `rows.length == 0` 로 이미 판정 가능 — **새 데이터 필드 불필요** |

## 4. 영향받는 테스트 (원문 단언 포함)

| 파일 | 영향 |
|---|---|
| [`ui_renderer.rs`](../pgml_editor/src/ui_renderer.rs:643) | 인라인 본문 스팬 테스트 삭제·대체(마커 전용 계약으로 갱신) |
| [`slint_smoke_test.rs`](../pgml_editor/tests/slint_smoke_test.rs:1) | 마커 문자열·조건 원문 단언 갱신 |
| [`render_fidelity_test.rs`](../pgml_editor/tests/render_fidelity_test.rs:1) | 각주 인라인 본문 기대값 제거 |
| [`wrap_rows_test.rs`](../pgml_editor/tests/wrap_rows_test.rs:1) | `footnote` 필드 유지 단언은 그대로 유효 |
| 신규 테스트 | ① 마커가 숫자만(대괄호 없음) ② 인라인 본문 미삽입 ③ `footnotes` 모델의 `line` 이 각주 블록 라인과 일치 ④ 각주 라인 `N.` 접두 ⑤ 빈 표 `rows.length == 0` 에서 ＋ 경로로 첫 행 생성 |
| [`manual_verification_ledger.json`](../plans/manual_verification_ledger.json:1) | 위첨자·호버·클릭·빈 표 항목 추가 검토(수동 검증 대상) |

## 5. 게이트

`cargo fmt --all -- --check` rc=0 · `cargo clippy --workspace --all-targets -- -D warnings` 경고 0 · `cargo test --workspace` 483+ passed / 0 failed

## 6. 위험

| 위험 | 대응 |
|---|---|
| 래핑이 마커 스팬을 조각내면 번호·클릭이 어긋난다 | [`wrap.rs`](../pgml_editor/src/wrap.rs:94) 가 `footnote` 를 조각마다 보존함을 기존 테스트가 보장 — 신규 테스트로 재확인 |
| `footnotes[n-1]` 인덱스 가정이 깨진다(번호 비연속) | 파서가 `FootnoteRef(idx)` 를 1..n 연속으로 부여하는지 테스트로 고정. 비연속이면 Rust 에서 `number → 항목` 매핑을 만들어 Slint 에 넘긴다 |
| 툴팁이 본문을 가린다 | 커서 아래·좌우 반전 배치, 본문 폭 상한(예: 320px) + 줄바꿈 |
| 빈 표 ＋ 버튼이 열 수를 모른다 | 기존 `row-added(after_row, cols)` 가 `cols` 를 요구한다 — `rows.length == 0` 일 때 열 수의 출처를 표 제목/헤더에서 파생할지 결정 필요(구현 시 실측) |

## 7. 범위 밖

- HTML/PDF/Markdown 렌더러 변경 없음(HTML 은 이미 `<sup><a href="#fnN">[N]</a></sup>` — 대괄호 유지).
- 각주 라벨(`[fn 라벨]`) 문법 변경 없음.
- 각주 → 참조 역방향 이동(양방향 링크)은 후속 후보.

---

## 8. `D3` 상세 명세 — 클릭 이동

### 8.0 전제: **스크롤-인투-뷰 기능이 현재 없다** (실측)

| 사실 | 근거 |
|---|---|
| [`editor.slint`](../pgml_editor/ui/editor.slint:932) 은 `flickable.viewport-y` 를 **읽기만** 한다(`content-top` 파생). 쓰기 지점 0건 | `viewport-y` 검색 결과 1건 = 읽기 |
| `handlers/search.rs` 에 `set_current_line`·스크롤 처리 **0건** — 검색 이동도 화면 밖이면 안 보인다 | 검색 결과 0건 |
| 라인 목록은 **가상화**(`window-first`·`window-last`)되어 화면 밖 라인 요소가 **인스턴스화되지 않는다** | [`editor.slint`](../pgml_editor/ui/editor.slint:933) |

→ 포커스만 옮기면 "아무 일도 안 일어난 것처럼" 보인다. 따라서 `D3` 는 **두 계약으로 분리**한다.

### `D3a` 포커스 이동 (필수)

```slint
// types.slint — MainWindow 콜백 (0-based, 기존 line-focused(idx) 관례와 동일)
callback footnote-activated(int line_idx);
```

- **발신 지점 2곳**: [`editor.slint`](../pgml_editor/ui/editor.slint:97) 마커 Text 영역 · [`table.slint`](../pgml_editor/ui/components/table.slint:248) 셀 내부 마커(각주는 표 셀에도 올 수 있다).
- **경로**: `PGMLTable` → `EditorCanvas` → `MainWindow` 로 기존 `table-cell-edited` 체인과 같은 방식의 전달.
- **Rust 핸들러** (`handlers/edit.rs` 에 추가, 기존 `handle_line_navigation` 옆):
  ```rust
  pub(crate) fn handle_footnote_activated(&self, line_idx_0based: i32)
  // ① 범위 검증: 0 <= line_idx < raw_lines.len() 이 아니면 무시(경계 방어)
  // ② ui.set_current_line(line_idx + 1);          // 기존 관례(1-based)
  // ③ ui.set_active_cursor_position(0);            // caret 를 라인 시작으로
  // ④ D3b 스크롤 요청(아래) — 이 단계가 없으면 이동이 안 보인다
  ```
- 검증: 각주 번호 `n` → `line` 매핑은 `D4` 모델이 정본이며 **Slint 는 `footnotes[n-1].line` 을 그대로 콜백 인자로 넘긴다**(Slint 에서 번호→라인 계산을 하지 않는다).

### `D3b` 스크롤-인투-뷰 — 정밀 설계 (신규 · 재사용 가능 유틸)

**왜 별도 계약인가:** 검색 이동·탐색기 이동도 같은 기능이 필요하다(현재 셋 다 부재). 여기서 한 번 만들고 재사용한다.

#### 구조 제약 (실측 · 설계를 지배하는 사실)

| 사실 | 근거 |
|---|---|
| 행은 **`VerticalLayout`** 안에 배치된다 — 행의 `y` 를 직접 지정할 수 없다(레이아웃이 결정) | [`editor.slint`](../pgml_editor/ui/editor.slint:962) |
| 창 판정이 **비대칭 상한/하한** 을 쓴다: `window-first = floor(content-top / row-height-max) - margin`, `window-last = ceil((content-top + h) / row-height-min) + margin` → 창은 **보이는 행의 상위집합** | [`editor.slint`](../pgml_editor/ui/editor.slint:933) |
| 창 밖 행은 내용이 인스턴스화되지 않고 **최소 높이(28px)만** 차지한다 → **content 좌표 ↔ 인덱스 매핑이 본질적으로 근사** | [`editor.slint`](../pgml_editor/ui/editor.slint:976) |
| `lines.length <= virtualize-min-lines(2000)` 이면 창을 열어 둔다(전 행 인스턴스화 = 정확) | [`editor.slint`](../pgml_editor/ui/editor.slint:977) |
| `viewport-height = lines-layout.preferred-height + …` — 스크롤 상한도 근사값 | [`editor.slint`](../pgml_editor/ui/editor.slint:960) |

**결론:** 한 번의 픽셀 계산으로는 목표를 정확히 맞출 수 없다. **"창에 넣고(근사) → 관측한 실제 y 로 보정"** 2단계가 필요하다.

#### 프로토콜 (3단계 · Slint 내부 완결)

```slint
// EditorCanvas
in-out property <int>  scroll-target-line: 0;   // 0 = 유휴. 1-based (current-line 과 같은 어휘)
in-out property <bool> scroll-pending: false;   // 보정 대기
property <length>      scroll-target-y: 0px;    // 목표 행이 보고한 viewport 내 y
property <length>      scroll-margin: 96px;     // 목표를 화면 상단에서 이만큼 띄운다
```

1. **접수(근사)** — `changed scroll-target-line` 에서 목표가 있으면
   `viewport-y = -((T - 1) × row-height-min)`(0 이하로 클램프).
   `row-height-min` 을 쓰는 이유: 창 판정의 **하한**이므로 이 값이면 `window-last ≥ T` 가 보장되어 **목표 행이 반드시 인스턴스화된다**(상위집합 성질).
2. **관측(행 → 부모 보고)** — `for` 루프의 각 행에서:
   ```slint
   property <bool> is-scroll-target: root.scroll-target-line == idx + 1;
   changed is-scroll-target => { ... }
   changed self.y => { if (root.scroll-target-line == idx + 1) {
       root.scroll-target-y = self.absolute-position.y - flickable.absolute-position.y; } }
   ```
   `y` 변경마다 다시 보고하므로 **레이아웃이 늦게 확정돼도 최신값**이 남는다(한 번 쓰고 마는 스냅샷 금지).
3. **보정(다음 프레임)** — `Timer { interval: 16ms; running: root.scroll-pending; triggered => … }`:
   ```
   content_y  = (-viewport.y) + scroll-target-y        // 목표의 content 좌표
   new_top    = clamp(content_y - scroll-margin, 0, max(0, viewport-height - flickable.height))
   viewport.y = -new_top
   scroll-pending = false;  scroll-target-line = 0     // 유휴로 복귀(재트리거 방지)
   ```

#### Rust 쪽 계약

```rust
// 핸들러는 순서를 지킨다 — 같은 함수 안에서 두 속성을 연속 세팅
ui.set_current_line(target_1based);
ui.set_active_cursor_position(0);
ui.set_scroll_target_line(target_1based);   // D3b 요청 (Slint 가 처리 후 0 으로 되돌린다)
```

_Slint 가 `scroll-target-line` 을 0 으로 되돌리므로 **Rust 는 재설정 외에 정리 코드를 두지 않는다**(상태 소유자가 한 곳).

#### 실패·후퇴 경로 (구현 시 컴파일로 먼저 확인 — 스파이크 1태스크)

| 확인 항목 | 불가 시 후퇴 |
|---|---|
| `changed self.y` + `self.absolute-position` 접근 | **후퇴 B:** 관측 대신 Rust 가 행 높이를 추정해(`wrap.rs` 의 래핑 행 수 × 폰트 행 높이) `scroll-target-content-y` 를 직접 주입. 정확도는 낮아지고 Theme 수치 복제가 생긴다(차선) |
| `Timer` 사용 가능 | **후퇴 A:** `scroll-pending` 을 `changed lines-layout.preferred-height` 에서 1회 소비(레이아웃 확정 시점 = 사실상 다음 프레임) |
| 둘 다 불가 | **후퇴 C:** 1단계 근사만 수행하고 사용자에게 스크롤을 맡긴다(이동은 되나 화면 밖일 수 있음) |

#### 경계 조건

| 상황 | 처리 |
|---|---|
| 목표가 문서 끝 부근 | `new_top` 상한 클램프로 과스크롤 금지 |
| 목표 라인이 표/코드 접힘 행(`height: 0px`) | 실제 높이 0 → `content_y` 가 인접 행과 같아져도 목표 인덱스는 이미 current-line 이므로 포커스는 유효 |
| 사용자가 스크롤 중 | 보정은 **1회성**(`scroll-pending` 소비 후 유휴) — 사용자 스크롤을 되돌리지 않는다 |
| 연속 이동(각주 여러 번 클릭) | 새 요청이 이전 `scroll-pending` 을 덮어쓴다(마지막 요청 우선) |
| `lines.length <= 2000` | 전 행 인스턴스화 → 2단계가 즉시 정확값을 보고(동일 프로토콜, 분기 없음) |

#### 검증 항목 (수동 — GUI 필요)

1. 1,000행 문서에서 문서 상단 각주 클릭 → 각주 라인이 **화면 상단 96px 여백**에 온다.
2. 5,000행(가상화 활성) 문서에서 같은 동작 → 동일 결과(창 밖 라인도 도달).
3. 이동 직후 caret 이 목표 라인에 있고 즉시 타이핑이 그 라인에 들어간다.
4. 이동 후 사용자가 휠 스크롤 → 보정이 되돌리지 않는다.

### `D3` 예외·경계

| 상황 | 동작 |
|---|---|
| 모델에 없는 번호(1..n 밖) | 콜백 무시(패닉 금지) |
| 각주 라인이 편집 중 삭제됨 | `footnotes` 모델이 다음 렌더에서 갱신 → 오래된 `line` 로 점프하지 않는다(모델은 렌더마다 재푸시) |
| 마커가 래핑으로 조각남 | `wrap.rs` 가 조각마다 `footnote` 를 보존하므로 조각 아무거나 클릭해도 같은 번호가 온다 |

---

## 9. `D4` 상세 명세 — 호버 툴팁

### 9.1 데이터 모델 (Slint)

```slint
// types.slint
export struct FootnoteItem {
    number: int,   // 1-based, 마커 번호와 동일
    text:   string, // 각주 본문(라벨 접두 포함)
    line:   int,   // 각주 블록 라인의 0-based 인덱스 (D3a 콜백 인자)
}

// MainWindow
in property <[FootnoteItem]> footnotes;   // Rust 가 렌더 시점에 푸시 (읽기 전용)
```

### 9.2 생성·푸시 (Rust)

```rust
// ui_renderer.rs
pub struct FootnoteAnchor { pub number: u32, pub text: String, pub line: usize }
pub struct RenderOutput { pub lines: Vec<ProcessedLine>, pub footnotes: Vec<FootnoteAnchor> }
pub fn render_document(doc: &Document, raw: &[String]) -> RenderOutput
pub fn render_with_raw_lines(doc: &Document, raw: &[String]) -> Vec<ProcessedLine>  // 기존 시그니처 = wrapper
```

- `footnotes` 는 **lines 와 같은 패스에서** 만들어진다(별도 순회로 만들면 라인 인덱스가 어긋난다).
- `line` 은 각주 블록의 **첫 라인** 인덱스(현재 각주 블록은 1줄 점유 — `footnote_raw_line_count = 1`).
- **푸시 지점**: `handlers::refresh_model()` 안, `ui.set_document_lines(...)` 와 **같은 호출에서** `ui.set_footnotes(editor_adapter::footnotes_to_model(&anchors))`. 두 모델이 다른 리프레시에서 갱신되면 클릭 대상이 한 리렌더 지연된다.
- `number` 연속성(1..n)은 파서가 보장하는지 테스트로 고정하고, 비연속이면 Rust 에서 `number → 항목` 맵을 만들어 Slint 인덱싱 가정을 제거한다(폴백 경로).

### 9.3 호버 상호작용 (Slint)

- 마커 Text 위에 `TouchArea`(폭 10px, 높이는 라인 높이) 를 겹친다. 슬라이드/클릭 판정은 이 `TouchArea` 하나가 담당한다.
- `changed marker-touch.has-hover => { root.footnote-hover-number = self.has-hover ? run.footnote : 0; }`
  — **호버마다 Rust 왕복 콜백을 만들지 않는다**(이벤트 폭주 방지 · 정본은 `footnotes` 모델).
- **툴팁 렌더**(MainWindow 오버레이, z-order 최상단):
  - 표시 조건: `footnote-hover-number > 0`
  - 본문: `footnotes[footnote-hover-number - 1].text`
  - 위치: 마커의 `absolute-position` 기준(아래 우선, 화면 하단이면 위로 반전)
  - 폭 상한 **320px** + `wrap: word-wrap`, 배경 `Theme.glass-surface`, `Theme.radius-md`, 그림자 `Theme.shadow-color`
  - 텍스트 없으면(모델 부재) 툴팁을 띄우지 않는다
- **구현 시 컴파일 확인 2건**: ① `TouchArea` 위 `changed has-hover` 패턴(이 코드베이스가 이미 쓰는 패턴) ② `absolute-position` 접근 가능 여부. 불가하면 Rust 콜백(`footnote-hovered(number)`/`footnote-unhovered()`)으로 후퇴하고 `footnote-hover-number` 를 Rust 가 세팅한다 — **후퇴 경로도 같은 모델을 읽으므로 계약은 유지된다.**

### 9.4 `D4` 예외·경계

| 상황 | 동작 |
|---|---|
| 호버 중 문서가 바뀌어 번호가 사라짐 | `footnote-hover-number` 를 0 으로 리셋(푸시 시 함께 처리) |
| 본문이 길다 | 320px 줄바꿈 + 툴팁은 최대 8줄(초과분 "…" — Slint `Text` 에 `max-lines` 있으면 사용, 없으면 폭 제한으로 제어) |
| 표 셀 안 마커 | `table.slint` 마커에도 같은 `TouchArea` 를 붙인다(구현 2곳, 동일 계약) |
| 마커와 본문이 인접 | B안 전환으로 본문이 줄에서 사라지므로 툴팁이 본문과 겹치지 않는다 |

---

## 11. `F-7` 상세 명세 — 빈 표 포커스 (실측 근거 포함)

### 11.0 왜 커서가 못 들어가는가 (코드 근거)

| 사실 | 근거 |
|---|---|
| 헤더는 **`rows[0]`** 이다 — 셀 루프가 `for row_idx in root.rows` 안에 있고 `row_idx == 0` 만 굵게 칠한다 | [`table.slint`](../pgml_editor/ui/components/table.slint:195) |
| 셀 포커스 진입은 **셀 `TouchArea` 클릭** 또는 `is-cell-focused` 전이에만 있다 → 행이 0개면 그 요소가 없다 | [`table.slint`](../pgml_editor/ui/components/table.slint:212) |
| `is-active` 전이 시 `rows.length == 0` 이면 `focused-row = -1`(= 제목 포커스)로 떨어진다 | [`table.slint`](../pgml_editor/ui/components/table.slint:46) |
| WYSIWYG(모드 0)에서 표 라인의 `TextInput` 은 **숨겨진다** → 제목조차 타이핑 불가 | [`editor.slint`](../pgml_editor/ui/editor.slint:1018) |
| 빈 표는 `[TL]`·`[/TBL]` **2줄**만 만든다(`2 + rows.len()`) | [`ui/table.rs`](../pgml_editor/src/ui/table.rs:13) |
| **열 수를 유도할 소스가 없다** — 열은 `[TR]|a|b|` 행에서만 온다. `rows.length == 0` 이면 제목·원문 어디에도 열 수가 없다 | 위 두 파일 |

→ **결손은 "포커스 가능 요소 0개 + 열 수 미지"** 두 가지다. 그래서 빈 상태 UI 가 **열 수까지 함께 결정**해야 한다.

### 11.1 결정 `D6-a` — 기본 열 수 = **2**

`rows.length == 0` 에서 ＋ 를 누르면 `row-added(-1, 2)` 를 발신한다. 열 수 기본값 2 의 근거: 최소 표(2열)가 편집 시작점으로 가장 쓸모 있고, 열은 기존 `col-added` ＋ 버튼으로 언제든 늘릴 수 있다. (제목·원문에서 유도하는 안은 **소스 부재로 불가**.)

### 11.2 Slint 변경 (`table.slint`)

```slint
// 행 루프 '앞'에 빈 상태 블록을 둔다 — 루프가 0회 실행되므로 겹침이 없다.
if root.rows.length == 0 : Rectangle {
    height: 64px;
    border-radius: Theme.radius-sm;
    background: Theme.surface-variant;
    HorizontalLayout {
        alignment: center;
        spacing: Theme.space-sm;
        Text { text: root.strings.table-empty-hint; font-size: Theme.font-size-label; color: Theme.on-surface-variant; }
        Rectangle {
            width: 28px; height: 28px;
            border-radius: Theme.radius-sm;
            background: empty-add-touch.has-hover ? Theme.primary.with-alpha(0.2) : transparent;
            Text { text: "＋"; color: Theme.primary; horizontal-alignment: center; vertical-alignment: center; }
            empty-add-touch := TouchArea {
                clicked => {
                    root.row-added(-1, 2);   // after_row = -1 = "첫 행 생성" 신호
                    root.focused-row = 0;
                    root.focused-col = 0;
                }
            }
        }
    }
}
```

- `table-empty-hint` 는 **새 i18n 키**(`Strings` 필드 + `ko`/`en` JSON + `catalog.rs` `KEYS`) — 라벨 하드코딩 금지(i18n 단일 테이블 규칙).
- `row-added(-1, 2)` 는 기존 콜백을 그대로 쓴다(새 콜백 0개).

### 11.3 Rust 변경 (`handlers/table.rs`)

```rust
// handle_table_row_added(line_idx, row_idx, num_cols)
// ① 경계 방어 — 삭제 핸들러와 같은 규칙을 먼저 적용한다
if row_idx < 0 {
    // Why 이 분기인가: 빈 표(행 0개)에는 "after_row" 로 가리킬 행이 없다.
    //   `row_idx as usize` 로 캐스팅하면 거대한 인덱스가 되어 조용히 무시된다(기존 삭제 핸들러가
    //   같은 함정을 이미 주석으로 남겼다 — handlers/table.rs:234).
    model.push_first_row(num_cols)      // = rows.push(vec![String::new(); num_cols]) 상당
} else {
    model.add_row(row_idx as usize, num_cols as usize)
}
let lines = model.apply_to_raw_lines(&mut lines);
```
- `table_editor.rs` 에 `push_first_row(&mut self, num_cols: usize)` 추가(또는 `add_row` 가 빈 모델을 허용하도록 계약 확장 — **둘 중 하나만**, 중복 구현 금지).
- `bump_version()` + `push_history(None)` 은 기존 행 추가 경로와 동일하게 유지(구조 변경은 병합 금지 — `table_history_contract_test` 가 지킨다).

### 11.4 경계 조건

| 상황 | 처리 |
|---|---|
| ＋ 를 두 번 빠르게 클릭 | 첫 클릭 후 `rows` 가 1행이 되어 빈 상태 블록이 사라진다 → 두 번째 클릭은 일반 ＋ 경로(마지막 행 뒤 추가) |
| `entry-direction == -1`(표 위로 성장) | 첫 행 생성 후에도 `focused-row = 0` 으로 고정(방향과 무관하게 첫 행이 헤더) |
| 표 편집 모드 2(텍스트 전용) | `PGMLTable` 자체가 렌더되지 않으므로 무관 — 원문 편집 가능 |
| 표가 비활성 라인 | 빈 상태 블록은 `is-active` 일 때만 ＋ 를 노출한다(비활성 표에서 우발적 편집 금지) |

### 11.5 검증

- 단위: `push_first_row(2)` → `apply_to_raw_lines` 결과가 유효한 `[TR]||`(2 빈 셀) 행을 만들고 `rows.len() == 1` · 이력 1스텝(`push_history(None)`).
- 단위: `row-added(-1, 2)` 핸들러가 패닉 없이 첫 행을 만든다(경계 방어 회귀).
- 수동: 빈 표(행 0) 활성 → ＋ 클릭 → 첫 행에 커서 → 타이핑이 그 셀에 들어간다.

---

## 12. `F-6` 상세 명세 — 호버 툴팁 (D3b 수준)

### 12.1 컴포넌트 경계와 신호 흐름 (실측 구조 기준)

| 계층 | 소유 | 책임 |
|---|---|---|
| rich-line 컴포넌트([`editor.slint`](../pgml_editor/ui/editor.slint:63)) | 마커 `TouchArea` | 호버 진입/이탈·클릭을 **번호**로만 보고(라인 인덱스를 모른다) |
| `EditorCanvas` 행 루프([`editor.slint`](../pgml_editor/ui/editor.slint:971)) | `footnotes` 모델·`footnote-hover-number` | 번호 → `line`/`text` 조회, `footnote-activated(line)` 로 변환 |
| `MainWindow` | `footnotes: [FootnoteItem]` · 툴팁 오버레이 | 툴팁 렌더 |

```slint
// rich-line 컴포넌트가 발신 (번호만 — 라인 인덱스는 행이 안다)
callback footnote-hovered(int number);
callback footnote-unhovered();
callback footnote-clicked(int number);

// EditorCanvas 행 루프 (기존 cell-edited 전달 방식과 동일한 배선)
footnote-clicked(n)  => { root.footnote-activated(root.footnote-line(n)); }
footnote-hovered(n)  => { root.footnote-hover-number = n; }
footnote-unhovered() => { root.footnote-hover-number = 0; }
```

**핵심 규칙: 번호 → 라인 변환은 `EditorCanvas` 의 순수 함수 하나만 한다.**

```slint
// Why 함수인가: 인덱스 범위 검사를 한 곳에 모은다(Slint 배열은 범위 밖 접근 시 런타임 오류).
pure public function footnote-line(n: int) -> int {
    if (n > 0 && n <= root.footnotes.length) { return root.footnotes[n - 1].line; }
    return -1;                       // -1 = 무효 → 호출부가 무시
}
pure public function footnote-text(n: int) -> string {
    if (n > 0 && n <= root.footnotes.length) { return root.footnotes[n - 1].text; }
    return "";
}
```

### 12.2 마커 `TouchArea` 기하

```slint
marker-touch := TouchArea {
    x: span-text.preferred-width;      // 마커 텍스트와 같은 x
    width: 10px;                        // D2 로 폭 예약이 10px 로 줄었다
    height: span-text.preferred-height;
    changed self.has-hover => {
        if (self.has-hover) { root.footnote-hovered(run.footnote); }
        else { root.footnote-unhovered(); }
    }
    clicked => { root.footnote-clicked(run.footnote); }
}
```
- 클릭·호버가 **같은 `TouchArea` 하나**를 쓴다(히트 영역 이중 정의 금지).
- 표 셀([`table.slint`](../pgml_editor/ui/components/table.slint:248))도 같은 3-콜백을 셀→표→캔버스로 전달한다.

### 12.3 툴팁 오버레이 (MainWindow 최상단)

```slint
if root.footnote-hover-number > 0 && editor.footnote-text(root.footnote-hover-number) != "" : Rectangle {
    x: clamp(마커_abs_x, 0, root.width - self.width);
    y: 마커_abs_y + 18px;              // 기본은 마커 아래
    width: min(320px, body-text.preferred-width + Theme.space-md * 2);
    background: Theme.glass-surface;
    border-color: Theme.glass-border; border-width: 1px;
    border-radius: Theme.radius-md;
    drop-shadow-color: Theme.shadow-color; drop-shadow-offset-y: 4px; drop-shadow-blur: 8px;
    body-text := Text {
        text: editor.footnote-text(root.footnote-hover-number);
        font-size: Theme.font-size-label;
        color: Theme.on-surface;
        wrap: word-wrap;
        max-width: 320px - Theme.space-md * 2;
    }
    TouchArea { }                      // 툴팁 위로 포인터가 지나가도 클릭이 본문에 닿지 않게 흡수
}
```

| 항목 | 값 | 근거 |
|---|---|---|
| 폭 상한 | 320px | 긴 각주가 본문을 덮지 않게 |
| 표시 지연 | **0ms** (즉시) | 지연은 "안 뜬다"는 인상을 만든다. 깜빡임은 호버 영역이 마커로 한정돼 실질적으로 없음 |
| 해제 시점 | 마커 이탈 · 클릭 직후 · `footnotes` 모델 갱신 시(번호 무효화) | 세 경로 모두 `footnote-hover-number = 0` |
| 화면 하단 | 마커 아래 공간 부족 시 위로 반전 | `y` 계산에 `root.height - y < tooltip_height` 조건 |

### 12.4 구현 시 컴파일 확인 2건 (스파이크 — `F-5b-0` 에 함께 수행)

| 확인 | 불가 시 후퇴 |
|---|---|
| rich-line 컴포넌트에서 `changed self.has-hover` 사용 | **후퇴 A:** `TouchArea` 대신 rich-line 이 `footnote-hovered` 를 `pointer-event` 로 발신 |
| 마커의 `absolute-position` 를 MainWindow 가 읽기 | **후퇴 B:** 툴팁 위치를 고정(편집 영역 우하단)으로 두고 내용만 표시 — 기능은 유지, 위치만 타협 |

### 12.5 검증

- 단위(순수 로직): `footnote-line(0)`/`footnote-line(n+1)` → `-1`(무효) · 정상 번호 → `footnotes[n-1].line`.
- 수동: ① 마커 호버 → 0ms 안에 본문 카드(320px 줄바꿈) ② 마커 이탈 → 즉시 사라짐 ③ 클릭 → 각주 라인으로 이동(D3) ④ 툴팁 위로 포인터가 지나가도 편집기에 클릭이 새지 않음.

---

## 13. 구현 순서 (의존 순)

```
F-5b-0(Slint API 스파이크 — 후퇴 경로 확정)   ← 먼저 1회 수행(설계 분기 3건을 데이터로 확정)
        │
F-1(B안 계약) → F-2(RenderOutput) → F-3(Slint 마커) → F-4(N. 접두)
                                      ├→ F-5/D3a(클릭 포커스) → F-5b-1(D3b 스크롤) → F-5b-2(검증) → F-8(테스트)
                                      └→ F-6/D4(툴팁: 3콜백 + pure 조회 + 오버레이)
F-7(빈 표) 은 F-3 과 독립 — 먼저 처리 가능 (i18n 키 1개 추가 동반)
```

**스파이크 1회로 확정할 것 (설계 분기 전부):**
1. `changed self.y` + `self.absolute-position` 접근 가능 여부 → D3b 2단계 관측 / 후퇴 B
2. `Timer` 사용 가능 여부 → D3b 3단계 보정 / 후퇴 A
3. rich-line 컴포넌트에서 `changed has-hover` + `absolute-position` → D4 툴팁 위치 / 후퇴 A·B

스파이크는 **코드 커밋 없이** 최소 `.slint` 조각을 컴파일해 3건을 예/아니오로 기록한다(결과는 이 ADR §15 에 남긴다).

---

## 14. ⚠️ B안의 전제 결함 — "각주 섹션" 은 아직 존재하지 않는다 (실측)

> **D1·D5 재검토 필요.** 이 절의 사실을 확인하기 전에 쓴 §2·§9 의 "본문은 각주 블록 라인 하나" 는 **현재 코드에서 성립하지 않는다.**

### 14.1 사실 (코드 근거)

| 사실 | 근거 |
|---|---|
| `[fn]…[/fn]` 은 **문단 인라인 파싱 중**에 처리된다 — 닫히면 `BlockType::Footnote` 를 **`self.footnotes` 별도 리스트**에 push 하고, 참조 위치에 `InlineSpan::new("") + FootnoteRef(idx)` 를 남긴다 | [`inline.rs`](../pgml/src/parser/inline.rs:239) |
| 그 블록은 **`.with_span(...)` 없이** 만들어져 `start_line == 0`(=`SourceSpan::unknown()`) 이다 | [`inline.rs`](../pgml/src/parser/inline.rs:255) · [`ast.rs`](../pgml/src/ast.rs:77) |
| 각주 블록은 `doc.blocks` **끝에** 붙는다 → 문서 순서(줄 순)와 어긋난다 | [`parser/mod.rs`](../pgml/src/parser/mod.rs:371) |
| `render_with_raw_lines` 는 `positions[bi].start_line == current_1based` 로 블록을 찾으므로 **`start_line = 0` 인 각주 블록은 절대 렌더되지 않는다** | [`ui_renderer.rs`](../pgml_editor/src/ui_renderer.rs:88) · 같은 파일 주석 `:115` |
| 따라서 화면의 각주 본문 표시 경로는 **`attach_footnote_bodies`(인라인) 단 하나**다 | [`ui_renderer.rs`](../pgml_editor/src/ui_renderer.rs:117) |
| 실제 사용 예 — **인라인 형태가 정본**이다: `…수 있다.[fn 반올림]…[/fn]` (한 줄) | [`Mola_mola.pgml`](../Mola_mola.pgml:47) · 같은 파일 `:4` |
| 다줄 형태도 있다: `[fn]` 단독 줄 + 내용 줄 | [`sample_format_stress.pgml`](../pgml_editor/tests/fixtures/sample_format_stress.pgml:29) |

### 14.2 함의 — B안은 3갈래 중 하나를 골라야 한다

| 안 | 방식 | 대가 |
|---|---|---|
| **B1** 파서 계약 변경 | 각주 블록에 실제 `SourceSpan` 을 부여 → `positions` 에 편입 → 작성 위치에 렌더 | ① 파서 계약 변경(pgml 크레이트) + `positions` **정렬 보정** 필요 ② 인라인 형태에서는 각주가 **문단과 같은 raw 줄**을 점유 → `raw 1:1` 카운트 충돌 |
| **B2** 문서 끝 합성 섹션 | 각주를 문서 끝에 합성 라인으로 추가 | **`raw 1:1` 불변식 파괴** — 편집 라인 인덱스·`current-line`·저장·표 라인 좌표가 전부 어긋난다. 대규모 변경 |
| **B3 (권장)** 읽기 전용 각주 패널 | 라인 모델을 건드리지 않고 **문서 끝 표시 영역(패널)** 에 `1. …, 2. …` 목록을 렌더. 각주 정의의 원문 줄로 이동 | 패널은 편집 대상이 아니다(편집은 원문 `[fn]…[/fn]` 에서) — 대신 `raw 1:1` 불변식이 그대로 유지된다 |

### 14.3 `B3` 채택 시 계약 (권장안)

- **앵커 산출**: 파서를 건드리지 않고 **원문 라인을 앞에서부터 스캔**해 k번째 `[fn` 출현 위치를 k번째 각주의 라인으로 본다(파서가 각주를 **발견 순서**로 번호를 매기므로 순서가 일치한다 — 새 테스트로 고정).
  - 검증: `Mola_mola.pgml` → 2건 각주, 앵커 라인 = 4 · 47. `sample_format_stress.pgml` → 앵커 라인 = 29.
- **`FootnoteAnchor.text`**: 기존 `footnote_bodies(doc)` 재사용(라벨 접두 포함).
- **`D5` 수정**: "각주 블록 라인에 `N.` 접두" → **패널 항목에 `N.` 번호**로 대체한다(정의 줄은 원문 그대로 유지 — 편집 중 텍스트를 건드리지 않는다).
- **`D1` 재확인**: `attach_footnote_bodies` 는 삭제한다 — 본문은 패널과 툴팁이 보여준다(중복 3곳 → 2곳).
- **`F-4` 무효화**: `misc::render_footnote_block` 은 계속 미사용(죽은 코드)으로 남는다 — 삭제 여부는 별건 결정.
- **패널 UI**: 문서 끝(스크롤 영역 내부 또는 하단 고정 바)에 접기 가능한 블록. `footnotes` 모델이 비면 렌더하지 않는다.

### 14.4 남은 위험

| 위험 | 대응 |
|---|---|
| 각주 순서와 `[fn` 스캔 순서가 어긋난다(중첩·주석 안 `[fn`) | 주석 라인(`//`)·코드 블록 내부는 스캔에서 제외 — 테스트로 고정 |
| 다줄 각주에서 앵커가 여는 줄을 가리킨다 | `[fn]` 여는 태그 줄이 곧 정의 위치 — 의도된 동작 |

---

## 15. 스파이크 결과 기록 (실행 후 기입)

| 확인 항목 | 결과 | 채택 경로 |
|---|---|---|
| `changed self.y` + `self.absolute-position` | (미실행) | D3b 2단계 / 후퇴 B |
| `Timer` | (미실행) | D3b 3단계 / 후퇴 A |
| rich-line `changed has-hover` + `absolute-position` | (미실행) | D4 툴팁 위치 / 후퇴 A·B |

---

## 16. **B3 확정 계약** (사용자 결정 2026-12-30) — 이 절이 §2·§9 의 해당 항목을 대체한다

### 16.1 대체되는 결정

| 기존 | **확정(B3)** |
|---|---|
| `D1` "본문 정본은 각주 블록 라인" | **각주 본문 정본은 `footnote_bodies(doc)`(AST 유래 파생 데이터)**. 화면에는 ① **읽기 전용 각주 패널** ② 호버 툴팁 — 두 곳에만 표시. 라인 모델에 각주 본문을 넣지 않는다 |
| `D5` "각주 블록 라인에 `N.` 접두" | **패널 항목에 `N.` 번호**. 정의 줄(원문)은 **건드리지 않는다** |
| `F-4` (`misc::render_footnote_block` 수정) | **무효** — 해당 함수는 계속 미사용(죽은 코드). 삭제는 별건 |

### 16.2 `F-1` 계약 — 마커 전용으로 좁히기

**삭제:** `attach_footnote_bodies` 와 그 호출부([`ui_renderer.rs`](../pgml_editor/src/ui_renderer.rs:117)) — 및 그 함수 전용 헬퍼가 있으면 함께.

**유지·불변:**
| 항목 | 계약 |
|---|---|
| `ProcessedLine.spans[].footnote` | **마커 스팬 전용**. 파서가 만든 `SpanAttr::FootnoteRef(n)` → `Some(n)` 매핑은 그대로 |
| `text != ""` + `footnote > 0` 스팬 | 파서는 만들지 않지만 **표시는 지원**한다 — 텍스트 뒤에 마커가 붙는다(§16.4-3) |
| `clean_text == spans 텍스트 연결` | 두 함수 모두 제거되므로 불변식이 오히려 **단순해진다** |
| `raw 1:1` | **불변** — 라인 수·인덱스 변화 0 |

**영향 테스트(갱신 대상)**: `ui_renderer.rs` 의 `attach_footnote_bodies` 관련 단언(인라인 본문 스팬 존재) → "본문 스팬 부재 + 마커 스팬만 존재" 로 반전. `render_fidelity_test.rs` 에 인라인 각주 본문 기대가 있으면 제거.

### 16.3 `F-2` 계약 — 앵커 산출 (파서 무변경)

```rust
// ui_renderer.rs (public)
pub struct FootnoteAnchor {
    pub number: u32,          // 1-based. 파서의 FootnoteRef 번호와 동일
    pub text: String,         // 본문(라벨 접두 포함) — 기존 footnote_bodies(doc) 값 재사용
    pub line: Option<usize>,  // 0-based raw 라인 인덱스. None = 스캔 실패(무효)
}

pub struct RenderOutput {
    pub lines: Vec<ProcessedLine>,
    pub footnotes: Vec<FootnoteAnchor>,
}

impl UIRenderer {
    pub fn render_document(&self, doc: &Document, raw_lines: &[String]) -> RenderOutput;
    // 기존 시그니처 보존 — 내부는 render_document(...).lines
    pub fn render_with_raw_lines(&self, doc: &Document, raw_lines: &[String]) -> Vec<ProcessedLine>;
}

/// k번째 `[fn` 출현 라인 = k번째 각주 앵커 (파서가 각주를 **발견 순서**로 번호 매기므로 순서가 일치한다).
fn footnote_anchors(raw_lines: &[String], texts: Vec<String>) -> Vec<FootnoteAnchor>;
```

**알고리즘 (단일 패스, 경계 명시):**
1. `texts = footnote_bodies(doc)`. 비면 `vec![]` 즉시 반환.
2. `raw_lines` 를 0-based 로 순회하며 **스킵 구간**을 추적한다:
   - 주석 라인: `trim_start().starts_with("//")` → 스킵
   - 코드 블록 내부: `trim_start().starts_with("[CD]")` → `in_code = true` / `starts_with("[/CD]")` → `false`; `in_code` 인 라인은 스킵
   - 표 셀 내부는 **스킵하지 않는다** — 각주는 셀에도 올 수 있다(`table.slint` 마커 지원과 정합)
3. 남은 라인에서 `[fn` 을 **대소문자 무시**로 검색해 출현 순서대로 `(k, line_idx)` 를 기록한다. 같은 라인에 2개 있으면 **두 번** 기록(같은 `line_idx`).
4. `texts` 를 순번대로 매핑해 `FootnoteAnchor` 를 만든다. 출현이 모자라면 `line = None`.

**호출·푸시 지점 (단일):**
```rust
// handlers::refresh_model()
let out = self.ui_renderer.render_document(&doc, &raw);
self.lines_model.set_vec(out.lines);          // 기존 경로
ui.set_footnotes(editor_adapter::footnotes_to_model(&out.footnotes));   // 새 경로 — 같은 호출 안
```
- 두 모델을 **같은 함수 안에서** 갱신한다(다른 리프레시에서 갱신되면 클릭 대상이 한 리렌더 지연).
- `footnotes_to_model`: `FootnoteAnchor → FootnoteItem { number, text, line: line.unwrap_or(-1) }`.
- 파싱 실패 폴백 경로(`render_raw_fallback`)에서도 앵커를 만든다 — `footnote_bodies` 가 빈 doc 이면 빈 목록이므로 자연히 0건.

**경계 처리:**

| 상황 | 결과 |
|---|---|
| `line == None`(스캔 실패) | Slint `footnote-line(n)` 이 `-1` → 클릭해도 이동 없음(툴팁은 정상) |
| 같은 라인에 각주 2개 | 두 앵커의 `line` 이 동일 — 이동은 같은 줄 |
| 각주 번호 비연속/누락 | `texts` 순번 기반이므로 번호는 항상 1..n — 파서와 어긋나면 **테스트가 먼저 실패**한다 |
| 문서가 편집됨 | 매 렌더마다 재계산 — 앵커가 stale 해지지 않는다 |

**검증(신규 테스트):**
| 테스트 | 기대 |
|---|---|
| `anchors_match_raw_lines_real_doc` | `Mola_mola.pgml` → 각주 2건, 앵커 라인 3 · 46(0-based) |
| `anchors_multiline_form` | `sample_format_stress.pgml` → 앵커가 `[fn]` 단독 줄 |
| `anchors_skip_comment_and_code_lines` | 주석/`[CD]` 내부 `[fn` 은 앵커가 아니다 |
| `anchors_two_per_line` | 한 줄 2개 → 같은 line_idx 2건 |
| `anchors_missing_occurrence_yields_none` | 본문만 있고 `[fn` 이 없는 문서 → `line = None` |

### 16.4 각주 패널 + 마커 (Slint 계약)

1. **패널**: 편집 영역 **하단 고정 바**, `footnotes.length > 0` 일 때만 렌더.
   ```slint
   if root.footnotes.length > 0 : Rectangle {
       height: min(160px, 28px * root.footnotes.length + 32px);
       // 헤더: root.strings.footnotes-panel-title
       for f[idx] in root.footnotes : Rectangle {
           Text { text: f.number + ". " + f.text; wrap: word-wrap; font-size: Theme.font-size-label; }
           TouchArea { clicked => { root.footnote-activated(f.line); } }
       }
   }
   ```
   - **새 i18n 키 1개**: `footnotes.panel-title` (ko/en/catalog `KEYS` + `Strings` 필드) — 라벨 하드코딩 금지.
   - **읽기 전용**: 편집 불가(편집은 원문 `[fn]…[/fn]` 에서). 클릭 = 이동.
2. **마커 표시**: `run.footnote > 0` 이면 항상 마커 `Text` 를 그린다(대괄호 없음, 숫자만).
3. **텍스트 + 마커 공존 스팬**(비정규): 마커는 `x: span-text.preferred-width` 에 놓이므로 텍스트 뒤에 붙는다 — 기존 기하 규칙 그대로.
4. **폭 예약**: `span-text.preferred-width + (span.footnote > 0 ? 10px : 0px)` — editor·table 각 2곳 총 4곳.

### 16.5 구현 순서 (B3 기준으로 §13 대체)

```
F-5b-0(스파이크 3건) → F-7(빈 표, 독립)
F-1(마커 전용) → F-2(앵커 + RenderOutput + 푸시) → F-3(마커 Slint 4곳) → F-16.4-1(패널)
      ├→ F-5(D3a 클릭) → F-5b-1(D3b 스크롤) → F-5b-2(검증)
      └→ F-6(D4 툴팁)
F-8(테스트) → F-9(게이트·커밋·PR)
```

---

## 17. `F-7` 최종 명세 — 빈 표 (실측 확정)

### 17.1 코드 사실 (구현을 지배하는 제약)

| # | 사실 | 근거 |
|:-:|---|---|
| 1 | 빈 표(`[TL]` + `[/TBL]`)에서 `from_raw_lines` 는 **rows = []** 로 파싱한다 — 다음 줄이 닫기 태그면 즉시 break | [`table_editor.rs`](../pgml_editor/src/table_editor.rs:112) |
| 2 | **셀 구분자는 `\|` 가 아니라 탭(`\t`) 또는 4칸 공백** 이다 | [`table_editor.rs`](../pgml_editor/src/table_editor.rs:119) |
| 3 | `add_row(after_row, n)` 는 `after_row >= rows.len()` 이면 **push**(뒤에 추가) | [`table_editor.rs`](../pgml_editor/src/table_editor.rs:208) |
| 4 | `handle_table_row_added` 는 `row_idx as usize` 로 캐스팅 → `-1` 이면 `usize::MAX` → **3번 규칙에 따라 push** = 빈 표에서 첫 행 생성이 **우연히** 성립 | [`handlers/table.rs`](../pgml_editor/src/handlers/table.rs:183) |
| 5 | `apply_to_raw_lines` 는 `find_table_end` 로 닫기 줄을 찾아 `splice(start..=end, new_markup)` — **빈 표에서도 2줄 → 3줄 교체가 성립** | [`table_editor.rs`](../pgml_editor/src/table_editor.rs:176) |
| 6 | 직렬화 정본은 `pgml::serialize::table::serialize_table` (문구 변환만 여기서) | [`table_editor.rs`](../pgml_editor/src/table_editor.rs:164) |
| 7 | `editor.slint` 는 `rows: line.table-rows` 를 그대로 넘긴다 → 빈 표는 `rows.length == 0` | [`editor.slint`](../pgml_editor/ui/editor.slint:1098) |
| 8 | 셀 포커스 진입은 셀 `TouchArea` 클릭 또는 `is-cell-focused` 전이뿐 → 행 0개면 진입점 **0개** | [`table.slint`](../pgml_editor/ui/components/table.slint:212) |

**결론:** Rust 쪽 새 API 는 **불필요**하다. 필요한 것은 ① Slint 빈 상태 UI ② `row_idx < 0` 의도를 **명시적 코드**로 만드는 것 ③ i18n 키 1개.

### 17.2 결정 `D6-a` — 첫 행 열 수 = 2 (확정)

`rows.length == 0` 에서 ＋ 클릭 시 `row-added(-1, 2)`. 열 수를 유도할 소스가 저장소에 없다(§11.0 표) — 2열이 최소 유용 표이며 기존 `col-added` ＋ 로 늘릴 수 있다.

### 17.3 Slint 변경 (`table.slint`) — 정확한 블록

행 루프(`for row_idx in root.rows`) **앞**에 둔다(루프 0회 실행이므로 겹침 없음):

```slint
if root.rows.length == 0 && root.table-edit-mode != 2 : Rectangle {
    height: 64px;
    border-radius: Theme.radius-sm;
    background: Theme.surface-variant;
    HorizontalLayout {
        alignment: center;
        spacing: Theme.space-sm;
        Text {
            text: root.strings.table-empty-hint;
            font-size: Theme.font-size-label;
            color: Theme.on-surface-variant;
        }
        // ＋ 는 활성 표에서만 노출 — 비활성 표 우발 편집 금지
        if root.is-active : Rectangle {
            width: 28px; height: 28px;
            border-radius: Theme.radius-sm;
            background: empty-add-touch.has-hover ? Theme.primary.with-alpha(0.2) : transparent;
            Text { text: "＋"; color: Theme.primary; horizontal-alignment: center; vertical-alignment: center; }
            empty-add-touch := TouchArea {
                clicked => {
                    root.row-added(-1, 2);
                    root.focused-row = 0;
                    root.focused-col = 0;
                }
            }
        }
    }
}
```

- `root.strings` 를 쓰려면 `PGMLTable` 에 **`in property <Strings> strings;`** 를 추가하고 `editor.slint` 배선(`strings: root.strings`) 1줄이 필요하다(현재 표 컴포넌트에는 `strings` 가 없다 — 하드코딩 금지 원칙상 빈 상태 문구도 i18n 경유).
- `row-added(-1, 2)` = 기존 콜백 재사용(새 콜백 0개).

### 17.4 Rust 변경 (`handlers/table.rs`) — 의도 명시

```rust
pub(crate) fn handle_table_row_added(&self, line_idx: i32, row_idx: i32, num_cols: i32) {
    let line_idx = line_idx as usize;
    let result = {
        let mut lines = self.raw_lines.borrow_mut();
        match TableEditViewModel::from_raw_lines(&lines, line_idx) {
            Some(mut model) => {
                // Why 이 분기인가: 빈 표(행 0개)에는 "after_row" 로 가리킬 행이 없다.
                //   종전 `row_idx as usize` 는 -1 을 usize::MAX 로 만들어 add_row 의
                //   `after_row >= len` 분기에 **우연히** 걸려 push 됐다 — 의도를 코드로 고정한다.
                let after_row = if row_idx < 0 { model.rows.len() } else { row_idx as usize };
                model.add_row(after_row, num_cols as usize);   // 문자열 유지: 소스 단언 테스트 대상
                Some(model.apply_to_raw_lines(&mut lines))
            }
            None => None,
        }
    };
    // 이하 dirty = true · push_history(None) · sync_document() 는 **현행 유지**
}
```

- **`model.add_row(` 리터럴을 유지**해야 [`table_history_contract_test.rs`](../pgml_editor/tests/table_history_contract_test.rs:82) 의 `body_extractor_returns_real_handler_bodies` 가 계속 통과한다(원문 단언 대상).
- 새 메서드(`push_first_row`)를 만들지 않는다 — `add_row` 계약으로 충분(중복 구현 금지).
- `model.rows` 가시성: 같은 크레이트 내 접근 가능 여부를 구현 시 확인(불가하면 `TableEditViewModel::row_count()` 1줄 접근자).

### 17.5 직렬화 결과 (테스트 기대값을 추측하지 않는다)

빈 표 + 2열 첫 행 → `serialize_table` 이 만드는 줄은 **탭 조인** 이므로 `[TL]` · `"\t"` · `[/TBL]` 형태가 된다. 테스트는 문자열을 손으로 적지 말고 **`try_to_pgml_markup()` 결과를 사용**한다:

```rust
let mut model = TableEditViewModel::from_raw_lines(&lines, 0).unwrap();
assert!(model.rows.is_empty(), "빈 표는 rows 0");
model.add_row(model.rows.len(), 2);
let markup = model.try_to_pgml_markup().unwrap();
assert_eq!(markup.len(), 3, "여는 줄 + 행 1 + 닫는 줄");
assert_eq!(markup[1].split('\t').count(), 2, "2열");
// 왕복: 다시 파싱하면 2셀 1행
```

### 17.6 경계 조건

| 상황 | 동작 |
|---|---|
| ＋ 두 번 빠른 클릭 | 첫 클릭 후 `rows.length` 가 1이 되어 빈 상태 블록이 사라진다 → 두 번째는 일반 ＋ 경로 |
| `entry-direction == -1` | 첫 행 생성 후 `focused-row = 0` 로 고정(첫 행이 헤더) |
| 표 편집 모드 2(텍스트 전용) | `PGMLTable` 미렌더 → 원문 편집으로 해결(빈 상태 UI 는 모드 0·1 전용) |
| 비활성 표 | ＋ 숨김(안내 문구만) — 우발 편집 금지 |
| `from_raw_lines` 가 None(표가 아닌 줄) | 기존과 동일하게 무시 |
| `serialize_table` 실패 | `apply_to_raw_lines` 가 원본을 건드리지 않고 오류 반환 → 토스트(현행 유지) |

### 17.7 테스트 목록

| 종류 | 테스트 | 기대 |
|---|---|---|
| 단위 | `empty_table_parses_to_zero_rows` | `[TL]` + `[/TBL]` → `rows.is_empty()` |
| 단위 | `first_row_added_to_empty_table` | `add_row(rows.len(), 2)` → markup 3줄 · 행 1 · 2열 |
| 단위 | `first_row_round_trips` | 위 markup 을 다시 `from_raw_lines` → rows 1 · cells 2 |
| 단위 | `row_added_with_negative_index_creates_first_row` | 핸들러에 `row_idx = -1` → raw_lines 가 3줄로 늘고 dirty·이력 1스텝 |
| i18n | `table_empty_hint_key_exists_in_both_locales` | ko/en 모두 비어 있지 않음(기존 sweep 테스트가 자동 검증) |
| 수동 | 빈 표 ＋ → 커서 → 타이핑 | 셀에 입력이 들어간다 |

### 17.8 i18n 키 추가 절차 (2키: `table-empty-hint`, `footnotes.panel-title`)

**5곳을 함께 고쳐야 한다** — 하나만 빠지면 `i18n_sweep_test` 가 실패한다:
1. [`types.slint`](../pgml_editor/ui/types.slint:137) `Strings` 구조체에 필드 2개 추가
2. [`editor.slint`](../pgml_editor/ui/editor.slint:1483) `Strings` 기본값 2줄 추가
3. [`assets/locales/ko.json`](../pgml_editor/assets/locales/ko.json) · `en.json` 각 2키
4. [`catalog.rs`](../pgml_editor/src/i18n/catalog.rs:57) `SLINT_KEYS` 배열 **크기 상수 갱신**(71 → 73) + 키 2개, `KEYS`(102 → 104) + `build()` 매핑 2줄
5. 표면 사용처(`table.slint` 빈 상태 · 패널 헤더)
