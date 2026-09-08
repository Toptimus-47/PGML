# ADR-003: Italic 서식에 Typestate Pattern 도입 여부

| 항목 | 내용 |
|:---|:---|
| **ADR ID** | ADR-003 |
| **상태** | 제안 (Proposed) |
| **영향 범위** | pgml-core, pgml-editor, Slint UI |
| **작성일** | 2025-01-xx |
| **관련 문서** | SDD_Revision_AST_v2.md, pgml-hotfix-ux-002, ADR-001 (Flat AST) |

---

## 1. 요약

본 ADR은 PGML 편집기의 Italic 서식 구현에 **Rust Typestate Pattern**을 도입할 것인지 결정한다. 
다섯 가지 접근법(A–E)을 평가하고, 현행 `bool` 기반 플랫 아키텍처와의 정합성, 이주 비용, 유지보수성,
그리고 진행 중인 핫픽스(`pgml-hotfix-ux-002`)와의 관계를 종합 분석하여 최종 결론을 제시한다.

---

## 2. 배경 및 현황

### 2.1 현재 Italic 아키텍처 (Flat Boolean)

현재 Italic은 **파이프라인 전역에서 `bool` 플래그**로 전달된다.

```
Source: [I]text[/I]
   → Lexer: Token::SpanOpen([SpanAttr::Italic])
   → Parser: ActiveAttrs { italic: bool } → InlineSpan { attrs: Vec<SpanAttr> }
   → Renderers:
       HTML: <em>text</em>
       MD: *text*
       UI (SpanData): italic: bool → Slint (font-italic)
       PDF: raw text (italic 미적용 상태)
```

**관련 타입 (총 5곳):**

| 위치 | 타입 | 필드/배리언트 | 직렬화 |
|:---|:---|:---|:---:|
| [`pgml/src/span.rs:7`](../pgml/src/span.rs:7) | `SpanData` | `italic: bool` | serde |
| [`pgml/src/lexer/mod.rs:12`](../pgml/src/lexer/mod.rs:12) | `SpanAttr` | `Italic` (unit variant) | serde |
| [`pgml/src/parser/inline.rs:12`](../pgml/src/parser/inline.rs:12) | `ActiveAttrs` | `italic: bool` | 내부 전용 |
| [`pgml_editor/ui/types.slint:4`](../pgml_editor/ui/types.slint:4) | `SpanData` (Slint) | `italic: bool` | Slint 구조체 |
| [`pgml_editor/src/editor_adapter.rs:60-63`](../pgml_editor/src/editor_adapter.rs:60) | 변환 로직 | `if span.italic { to_unicode_italic() }` | 변환 시점 |

### 2.2 핫픽스 pgml-hotfix-ux-002

[`kanban_hotfix.md`](../kanban_hotfix.md)에 따르면 현재 `editor_adapter.rs`의 `to_unicode_italic` 함수(Unicode Mathematical Italic 치환)를 제거하고, Slint의 `font-italic` synthetic oblique로 대체할 예정이다. 이는 데이터 무결성(원본 텍스트 보존)과 CJK 이탤릭 표현을 동시에 달성하기 위함이다.

### 2.3 주요 제약 조건

1. **Flat AST 구조** (`SDD_Revision_AST_v2.md §3.1`) — 인라인 요소 중첩 없음, `Vec<SpanAttr>`로 모든 속성을 평탄화
2. **다중 속성 공존** — Bold+Italic+Underline 등이 동시에 하나의 `InlineSpan`에 적용 가능
3. **5개 이상의 bool 속성** — Bold, Italic, Underline, Strikethrough, Highlight, Color
4. **serde 직렬화** — AST는 `Serialize`/`Deserialize`가 필요함
5. **CJK 제약** — 이탤릭은 CJK 문자에 시각적 효과가 없음 (synthetic oblique로 우회 예정)

---

## 3. 접근법 평가

### 접근법 A: Generic SpanData with Marker Types

```rust
struct SpanData<F = Plain> {
    text: String,
    _marker: PhantomData<F>,
}
struct Plain;
struct Italic;
```

| 평가 항목 | 결과 |
|:---|:---|
| **컴파일 타임 안전성** | ✅ SpanData의 서식 상태를 타입으로 보장 |
| **기존 코드 영향** | 🔴 **파괴적.** 모든 `SpanData` 사용처에 제네릭 파라미터 추가 필요 |
| **serde 호환성** | 🔴 PhantomData는 serde 파생에서 문제. 별도 직렬화 전략 필요 |
| **Flat AST 정합성** | 🔴 다중 속성(Bold+Italic)은 2^N 제네릭 폭발 또는 중첩 제네릭 필요 |
| **성능** | ⚪ Zero-cost (단형성화 가능) |
| **CJK 처리** | ⚪ 타입 수준 CJK 감지 불가 → 여전히 런타임 분기 필요 |
| **결론** | **기각.** 2^5=32개 조합에 대한 제네릭 폭발이 실용적이지 않음 |

### 접근법 B: Const Generics

```rust
struct SpanData<const ITALIC: bool = false, const BOLD: bool = false> {
    text: String,
}
```

| 평가 항목 | 결과 |
|:---|:---|
| **컴파일 타임 안전성** | ✅ bool const generic으로 상태 인코딩 가능 |
| **기존 코드 영향** | 🔴 **파괴적.** 모든 `Vec<SpanData>` 사용처에 const generic 추론 필요 |
| **serde 호환성** | ⚪ const generic은 serde에서 지원하나, 모든 조합에 대한 impl 필요 |
| **Flat AST 정합성** | 🔴 `Vec<SpanAttr>`가 `Vec<SpanData>`로 변환될 때 타입이 동적 결정 → const generic 불가 |
| **성능** | ✅ Zero-cost, 단형성화 보장 |
| **CJK 처리** | 🔴 타입 시스템으로 CJK 감지 불가 |
| **결론** | **기각.** AST의 동적 속성 집합을 컴파일 타임에 알 수 없음 |

### 접근법 C: Typestate Parser State Machine

```rust
struct Parser<S = Outside> { ... }
struct Outside;
struct InsideItalic;
```

| 평가 항목 | 결과 |
|:---|:---|
| **컴파일 타임 안전성** | ✅ 잘못된 상태에서의 메서드 호출을 컴파일 차단 |
| **기존 코드 영향** | 🔴 파서 구조체 완전 재작성 필요 |
| **다중 속성 처리** | 🔴 **가장 치명적.** Bold+Italic 동시 활성은 선형 상태 기계로 표현 불가 (→ 상태 폭발) |
| **Flat AST 정합성** | 🔴 Flat 구조에서는 "들어가고 나오는" 중첩 개념이 없음 |
| **성능** | ⚪ Zero-cost (상태가 유닛 타입이므로) |
| **CJK 처리** | 🔴 관련 없음 |
| **결론** | **기각.** Flat AST와 다중 속성 구조에 정면으로 위배됨 |

### 접근법 D: Typestate Renderer Dispatch

```rust
trait FormatStyle { fn render(&self, text: &str) -> String; }
struct Normal;
struct Italic;
impl FormatStyle for Normal { ... }
impl FormatStyle for Italic { ... }
```

| 평가 항목 | 결과 |
|:---|:---|
| **컴파일 타임 안전성** | ✅ 트레이트 경계로 특정 스타일 전용 렌더러 보장 |
| **기존 코드 영향** | 🟡 렌더러 계층만 영향, AST/파서 불변 |
| **serde 호환성** | ✅ Renderer 트레이트는 직렬화 대상이 아님 |
| **Flat AST 정합성** | 🔴 다중 속성 조합마다 별도 impl 필요 (Bold+Italic, Bold+Italic+Underline, ...) |
| **성능** | 🟡 정적 디스패치 가능하나, 5개 속성 조합에 대한 폭발 문제 |
| **CJK 처리** | ⚪ `FontStyle` 열거형에 CJK 분기 로직을 추가 가능 |
| **결론** | **보류.** 단일 속성 Italic 전용으로는 적합하나, 5개 속성 확장 시 유지보수 불가 |

### 접근법 E: Bitflags-based Typestate (Hybrid)

```rust
#[derive(Clone, Copy)]
struct FormatFlags(u8);
impl FormatFlags {
    const ITALIC: u8 = 0b0001;
    fn has_italic(self) -> bool { self.0 & Self::ITALIC != 0 }
    fn with_italic(self) -> Self { Self(self.0 | Self::ITALIC) }
}
```

| 평가 항목 | 결과 |
|:---|:---|
| **컴파일 타임 안전성** | 🟡 `bool`보다는 안전하나, 엄격한 타입 상태 기계는 아님 |
| **기존 코드 영향** | ✅ **최소.** `SpanData` 내부만 교체. 외부 API는 `has_italic()` 메서드로 추상화 가능 |
| **serde 호환성** | ✅ `#[derive(Serialize, Deserialize)]` 단순 지원 (u8로 직렬화) |
| **Flat AST 정합성** | ✅ 플랫 구조와 완벽 호환. 여러 속성을 하나의 비트필드로 표현 |
| **성능** | ✅ 비트 연산은 단일 CPU 명령어, stack size 유지 (u8 하나 추가) |
| **이전 용이성** | ✅ 기계적 리팩토링 가능 — `if italic` → `if flags.has_italic()` |
| **CJK 처리** | ⚪ `FormatFlags::ITALIC` + `FormatFlags::OBLIQUE`로 분기 가능 |
| **확장성** | ✅ 8속성까지 비트 확장 가능 (Color 제외) |
| **결론** | **선택.** 실용성과 안전성의 최상 균형 |

---

## 4. 상세 비교

| 기준 | 현재(bool) | A (제네릭) | B (const generic) | C (파서 SM) | D (렌더러 SM) | E (Bitflags) |
|:---|:---:|:---:|:---:|:---:|:---:|:---:|
| 리팩토링 비용 | 0 | 극대 | 극대 | 대 | 중 | **소** |
| 컴파일 안전성 | 낮음 | 높음 | 높음 | 높음 | 중간 | **중간** |
| serde 유지 | ✅ | ❌ | ⚠️ | ✅ | ✅ | **✅** |
| Flat AST 적합 | ✅ | ❌ | ❌ | ❌ | ⚠️ | **✅** |
| 다중 속성 | ✅ | ❌ | ❌ | ❌ | ⚠️ | **✅** |
| 성능 오버헤드 | 0 | 0 | 0 | 0 | 0 | **0** |
| CJK 분기 | 런타임 | 런타임 | 런타임 | 런타임 | 런타임 | **런타임** |
| 점진적 이전 | N/A | ❌ | ❌ | ❌ | ⚠️ | **✅** |

---

## 5. 권장 사항

### 최종 결정: **Approach E (Bitflags-based FormatFlags) 채택**

Typestate Pattern의 순수한 형태(A–D)는 PGML의 **Flat AST + 다중 속성 + 동적 속성 집합** 구조와 근본적으로 충돌한다.
반면, Bitflags 기반 newtype(E)은 다음과 같은 이점을 제공한다:

1. **점진적 마이그레이션**: `bool`을 한 번에 하나씩 `FormatFlags`로 대체 가능
2. **최소 침습**: `SpanData` 외부 API는 `has_italic()` getter/setter로 추상화
3. **serde 완벽 호환**: `u8` 단일 필드로 직렬화 (기존 5개 `bool`보다 효율적)
4. **확장성**: 향후 속성 추가 시 비트만 추가 (최대 8개)
5. **핫픽스 정합성**: `pgml-hotfix-ux-002`와 충돌 없음 — 오히려 `FormatFlags::OBLIQUE` 비트를 추가하여 CJK 처리 로직을 캡슐화 가능

### 비권장 사항

- **접근법 A–C**: PGML 아키텍처에 부적합. 제네릭/const generic/상태 기계 모두 Flat AST와 양립 불가
- **접근법 D**: Italic만 단독 고려 시 가능하나, 5개 속성 조합에서는 비현실적
- **순수 typestate**: Italic이라는 **단일 속성 하나**를 위해 전체 아키텍처를 재설계하는 것은 과잉 공학

---

## 6. 마이그레이션 경로

### Phase 1: FormatFlags 타입 정의 (pgml-core)

**영향 파일:**
| 파일 | 변경 사항 |
|:---|:---|
| [`pgml/src/span.rs:7`](../pgml/src/span.rs:7) | `SpanData`의 5개 `bool` 필드를 `FormatFlags(u8)`로 대체 |
| [`pgml/src/lexer/mod.rs:12`](../pgml/src/lexer/mod.rs:12) | `SpanAttr::Italic` 등 — lexer 레벨은 불변 (토큰 단위) |
| [`pgml/src/ast.rs:152`](../pgml/src/ast.rs:152) | `InlineSpan::attrs: Vec<SpanAttr>` — AST 레벨 불변 |
| [`pgml/src/parser/inline.rs:12`](../pgml/src/parser/inline.rs:12) | `ActiveAttrs`의 bool 필드를 `FormatFlags`로 대체 |

**세부 설계:**

```rust
// pgml/src/span.rs
use bitflags::bitflags;

bitflags! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub struct FormatFlags: u8 {
        const BOLD          = 0b0000_0001;
        const ITALIC        = 0b0000_0010;
        const UNDERLINE     = 0b0000_0100;
        const STRIKETHROUGH = 0b0000_1000;
        const HIGHLIGHT     = 0b0001_0000;
        const OBLIQUE       = 0b0010_0000;  // CJK synthetic oblique (hotfix 대비)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpanData {
    pub text: String,
    pub flags: FormatFlags,
    pub has_color: bool,
    pub color: String,
}
```

**테스트 요구사항:**
- 기존 `SpanData` 생성 코드가 `FormatFlags::new()`로 대체되는지 검증
- `FormatFlags`의 비트 연산 단위 테스트
- 기존 `serde` 직렬화/역직렬화 호환성 테스트 (이전 `bool` 필드와의 차이 문서화)

### Phase 2: ActiveAttrs 교체 (pgml-core)

```rust
// pgml/src/parser/inline.rs
pub(crate) struct ActiveAttrs {
    pub(crate) flags: FormatFlags,
    pub(crate) color: Option<ColorVal>,
}

impl ActiveAttrs {
    pub(crate) fn apply_open(&mut self, attrs: &[SpanAttr]) {
        for attr in attrs {
            match attr {
                SpanAttr::Bold => self.flags |= FormatFlags::BOLD,
                SpanAttr::Italic => self.flags |= FormatFlags::ITALIC,
                // ...
            }
        }
    }
}
```

**영향 파일:** [`pgml/src/parser/inline.rs`](../pgml/src/parser/inline.rs)
- `ActiveAttrs` 구조체 내 5개 `bool` → `FormatFlags` 단일 필드
- `apply_open`/`apply_close`/`to_vec` 메서드 대체
- **내부 전용 타입이므로 외부 영향 없음**

### Phase 3: Renderers 업데이트 (pgml-editor)

**영향 파일:** 여러 렌더러 파일

| 렌더러 | 변경 내용 |
|:---|:---|
| [`pgml_editor/src/ui_renderer.rs:200-236`](../pgml_editor/src/ui_renderer.rs:200) | `inline_spans_to_span_data()` — `if italic` → `if flags.contains(ITALIC)` |
| [`pgml_editor/src/html_renderer.rs:154-161`](../pgml_editor/src/html_renderer.rs:154) | `render_inline_to_html()` — 동일 패턴 |
| [`pgml_editor/src/markdown_renderer.rs:173`](../pgml_editor/src/markdown_renderer.rs:173) | `render_inline_to_md()` — 동일 패턴 |
| [`pgml_editor/src/pdf_renderer.rs`](../pgml_editor/src/pdf_renderer.rs) | Italic 처리 로직 (추가) |
| [`pgml_editor/src/editor_adapter.rs:60-63`](../pgml_editor/src/editor_adapter.rs:60) | `span.italic` → `span.flags.contains(FormatFlags::ITALIC)` |

### Phase 4: Slint UI 타입 업데이트 (pgml-editor/ui)

**영향 파일:** [`pgml_editor/ui/types.slint:4`](../pgml_editor/ui/types.slint:4)

```slint
export struct SpanData {
    text:          string,
    flags:         int,   // FormatFlags를 int로 전달
    has-color:     bool,
    color:         color,
}
```

**참고:** Slint는 `bitflags`를 직접 표현할 수 없으므로 `int`로 전달하고, `.slint` 측에서 비트 마스킹:

```slint
// editor.slint
property <bool> italic: span.flags & 2 != 0;
property <bool> bold: span.flags & 1 != 0;
font-italic: self.italic;
font-weight: if self.bold: 700 else: 400;
```

---

## 7. 핫픽스 pgml-hotfix-ux-002와의 관계

| 이슈 | 상태 |
|:---|:---|
| **충돌 여부** | ❌ 충돌 없음 |
| **시너지** | ✅ `FormatFlags::OBLIQUE`(0b0010_0000) 비트를 통해 CJK oblique 여부를 명시적으로 표현 가능 |
| **이전 순서** | 핫픽스 UX-002를 **먼저** 적용한 후 ADR-003을 적용할 것 |

**이유:**
1. 핫픽스 UX-002는 `to_unicode_italic` 제거와 Slint `font-italic` 복원이라는 단순한 변경
2. ADR-003은 타입 시스템 전반의 리팩토링
3. 핫픽스를 먼저 적용하면 ADR-003 적용 시 변경 범위가 명확해짐

**권장 순서:**
```
1. pgml-hotfix-ux-002 (to_unicode_italic 제거, 단순 bool 유지)
2. ADR-003 Phase 1 (FormatFlags 타입 정의, pgml-core)
3. ADR-003 Phase 2 (ActiveAttrs 교체)
4. ADR-003 Phase 3~4 (렌더러/UI 업데이트)
```

---

## 8. 위험 요소 및 완화 전략

| 위험 | 설명 | 완화 |
|:---|:---|:---|
| **bitflags 크레이트 의존성** | 새로운 외부 의존성 추가 | Rust 표준 `std::mem::discriminant` 기반 자체 구현 가능 |
| **Slint int 전달** | 타입 안전성 저하 | Slint 측에서 비트 마스킹 래퍼 함수 제공 |
| **레거시 렌더러 호환** | `legacy_renderer.rs` 수정 금지 규칙 | 레거시 렌더러는 `SpanData`의 `bool` 필드에 직접 접근하지 않음 → `flags: FormatFlags`만 교체하면 자동 대응 |
| **PDF 렌더러 Italic 미구현** | PDF에서 Italic이 아직 동작하지 않음 | 별도 핫픽스로 처리, ADR-003과 무관 |

---

## 9. 결론

**Typestate Pattern의 순수한 형태(A–D)는 PGML의 Flat AST 아키텍처에 부적합하다.**
단일 속성(Italic)만을 위해 전체 타입 시스템을 재설계하는 것은 비용 대비 이점이 크지 않다.

대신 **Bitflags 기반 `FormatFlags` newtype(E)**을 채택하여:

1. 각 렌더러/어댑터에서 `if italic` → `if flags.contains(ITALIC)`로 기계적 대체
2. 향후 새로운 속성(예: OBLIQUE) 추가 시 비트만 확장
3. serde 호환성 유지
4. 점진적 마이그레이션 가능

이 결정은 **"실용적인 안전성(practical safety)"** 을 추구하며, 
순수한 타입 이론보다 현실적인 코드베이스 유지보수를 우선시한다.

---

## 10. 참고 자료

- [Rust Typestate Pattern (Rust Design Patterns)](https://rust-unofficial.github.io/patterns/patterns/behavioural/typestate.html)
- [bitflags crate documentation](https://docs.rs/bitflags/latest/bitflags/)
- [PGML Flat AST Design (SDD_Revision_AST_v2.md §3.1)](../docs/ARCHITECTURE.md)
- [Hotfix UX-002: Synthetic Oblique for CJK](../kanban_hotfix.md)
- [SpanData current definition](../pgml/src/span.rs:7)
- [ActiveAttrs current definition](../pgml/src/parser/inline.rs:12)
