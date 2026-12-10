# ADR-003 확정 기록 — FormatFlags 단일 비트필드 전환

| 항목 | 내용 |
|:---|:---|
| **ADR ID** | ADR-003 (본 문서는 `plans/italic_typestate_adr.md` 의 **확정본**이다) |
| **상태** | **Accepted (확정) · Implemented (구현 완료)** — M0~M6 완료 |
| **확정일** | 2026-12-10 |
| **기준선 커밋** | `e3f7073` — `cargo test --workspace` **389 passed / 0 failed**, `cargo clippy --workspace --all-targets -- -D warnings` 경고 0 |
| **구현 게이트** | `cargo build --workspace` 성공 · `cargo test --workspace` **397 passed / 0 failed**(+8) · clippy 경고 **0** |
| **구현 특이사항** | Slint 에 비트 AND 연산자가 없어 표면 판정을 `FormatFlags.has()`(모듈러 산술)로 구현 — §6.2 정정 기록 |
| **결정 대시보드** | [`plans/adr003_formatflags_dashboard.html`](adr003_formatflags_dashboard.html) |
| **영향 범위** | `pgml` (공개 데이터 계약) · `pgml_editor` (소비처) · Slint 표면 3파일 |
| **선행 ADR** | ADR-004 G7 (렌더러의 이탤릭 문자 치환 금지) · ADR-S5 D1=A (`SpanData` 확장) |

---

## 1. 확정 결정 요약

| ID | 결정 항목 | **확정값** | 한 줄 근거 |
|:--:|---|:--:|---|
| `F1` | 비트 배치 | **A** | ADR-003 원안 6비트 동결 — 직렬화 정수값이 문서 계약이 된다 |
| `F2` | 의존성 | **B** | `bitflags` 미도입 — 수제 newtype 으로 기능 동등 + 의존성 0 |
| `F3` | 구버전 JSON | **A** | 커스텀 `Deserialize` 로 구 bool 5필드 수용 (기존 레거시 테스트 유지) |
| `F4` | Slint 전달 | **A** | `flags: int` + 전역 상수, 표면에서 비트 마스킹 |
| `F5` | OBLIQUE 비트 | **A** | 비트만 예약(미사용) — 향후 synthetic oblique 토대 |
| `F6` | 기존 bool 필드 | **A** | 전면 제거 — 동일 커밋에서 전 소비처 갱신, 누락은 컴파일 에러로 검출 |
| `F7` | git 원격·이력 | **A** | `PGML` → `origin` 정규화 + FF 푸시 전용, 이력 재작성은 백업 태그 + 명시 승인 |

**요약 문자열:** `F1=A F2=B F3=A F4=A F5=A F6=A F7=A`

---

## 2. F1 — 비트 배치 (동결)

| 플래그 | 비트 | 값 | 대응 PGML 태그 | 닫기 태그 정규명 |
|---|:--:|:--:|---|---|
| `BOLD` | 0 | `0b0000_0001` (1) | `[B]` | `B` |
| `ITALIC` | 1 | `0b0000_0010` (2) | `[I]` | `I` |
| `UNDERLINE` | 2 | `0b0000_0100` (4) | `[U]` / `[UL]` | `UL` |
| `STRIKETHROUGH` | 3 | `0b0000_1000` (8) | `[CL]` | `CL` |
| `HIGHLIGHT` | 4 | `0b0001_0000` (16) | `[HL]` | `HL` |
| `OBLIQUE` | 5 | `0b0010_0000` (32) | (없음 — 예약) | — |
| (예비) | 6–7 | `0b1100_0000` | 미사용 | — |

**불변 규칙**

1. 위 값은 **영구 고정**이다. 변경은 ADR 개정 + 마이그레이션 없이는 불가하다.
2. **색(`has_color`, `color`)과 각주(`footnote`)는 비트가 아니다** — 기존 필드를 유지한다.
3. 상위 미지정 비트(6·7)는 현재 0 이며, 미래 확장용으로 남긴다.

---

## 3. F2 — `FormatFlags` 타입 계약 (수제 newtype, 의존성 0)

### 3.1 정의

```rust
// pgml/src/span.rs
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct FormatFlags(u8);
```

### 3.2 공개 API (동결 시그니처)

```rust
impl FormatFlags {
    pub const EMPTY: Self;
    pub const BOLD: Self;
    pub const ITALIC: Self;
    pub const UNDERLINE: Self;
    pub const STRIKETHROUGH: Self;
    pub const HIGHLIGHT: Self;
    pub const OBLIQUE: Self;          // 예약 — 이번 범위에서 미사용

    pub const fn from_bits_truncate(bits: u8) -> Self;
    pub const fn bits(self) -> u8;
    pub const fn contains(self, other: Self) -> bool;
    pub const fn is_empty(self) -> bool;
    pub fn insert(&mut self, other: Self);
    pub fn remove(&mut self, other: Self);
}

impl std::ops::BitOr for FormatFlags      { type Output = Self; /* ... */ }
impl std::ops::BitOrAssign for FormatFlags  { /* ... */ }
impl std::ops::BitAnd for FormatFlags      { type Output = Self; /* ... */ }
```

### 3.3 설계 규칙

1. **`!`(Not) 연산자는 제공하지 않는다.** 비트 반전은 미지정 비트까지 켜므로 위험하다 — 속성 해제는 `remove()` 단일 경로만 사용한다.
2. `from_bits_truncate` 는 **알려진 비트(0~5)만 보존**하고 나머지는 버린다. 이는 구버전이 신버전 데이터를 읽을 때 모르는 비트를 조용히 버리는 동작이며, 단일 저장소 전제에서 허용한다(문서화 의무).
3. `Default` 는 `EMPTY`(0) 이다. 구조체 기본값·`#[serde(default)]` 와 일치한다.
4. `pgml/src/lib.rs` 의 `pub use` 재공개는 **하지 않는다**(기존 캡슐화 방침 유지). 소비처는 `pgml::span::FormatFlags` 경로로 접근한다.

---

## 4. F3 — 직렬화 계약 (신 포맷 + 구 포맷 수용)

### 4.1 신 포맷 (정본, 쓰기)

```json
{ "text": "굵게", "flags": 1, "has_color": false, "color": "", "footnote": null }
```

- `flags` 는 **정수** 하나. 직렬화는 항상 신 포맷만 출력한다(구 bool 키를 다시 쓰지 않는다).

### 4.2 구 포맷 (읽기 전용 수용)

다음 키가 있으면 비트로 조립한다.

| 구 키 | 조립 |
|---|---|
| `bold: true` | `|= BOLD` |
| `italic: true` | `|= ITALIC` |
| `underline: true` | `|= UNDERLINE` |
| `strikethrough: true` | `|= STRIKETHROUGH` |
| `highlight: true` | `|= HIGHLIGHT` |

**우선순위 규칙 (동결)**

1. `flags` 키가 **존재하면 그 값이 정본**이며 구 bool 키는 무시한다.
2. `flags` 키가 없을 때만 구 bool 키를 OR 조립한다(모두 없으면 `EMPTY`).
3. `text` 는 필수. `has_color`/`color`/`footnote` 기본값은 기존과 동일(`false` / `""` / `None`).
4. 구현 방식: `#[serde(from = "SpanDataWire")]` 중간 구조체(`flags: Option<u8>` + 구 bool 5개 `Option<bool>`) → 변환. `Serialize` 는 신 포맷만 출력하므로 `#[serde(into = "SpanDataWire")]` 는 쓰지 않고 정규 `Serialize` 파생을 유지한다.

### 4.3 유지해야 하는 기존 테스트

[`pgml/src/span.rs:99`](../pgml/src/span.rs:99) 의 "구버전 JSON 역직렬화" 테스트는 **삭제 금지**이며, 구 bool 5필드 조립 결과까지 단언하도록 확장한다.

---

## 5. `SpanData` 최종 형태 (F6=A 반영)

```rust
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "SpanDataWire")]
pub struct SpanData {
    pub text: String,
    pub flags: FormatFlags,
    pub has_color: bool,
    pub color: String,
    #[serde(default)]
    pub footnote: Option<u32>,
}
```

**제거되는 필드:** `bold`, `italic`, `underline`, `strikethrough`, `highlight` — **접근자 병행 없이 전면 제거**. 누락된 소비처는 컴파일 에러로 검출한다(`#[deprecated]` 병행 금지: 두 표현 공존은 SSOT 위반이며 clippy `-D warnings` 와 충돌한다).

---

## 6. F4 — Slint 전달 규약

### 6.1 `ui/types.slint`

```slint
export struct SpanData {
    text:          string,
    flags:         int,     // FormatFlags.bits() 를 그대로 전달
    has-color:     bool,
    color:         color,
    footnote:      int,     // 0 = 참조 없음 (기존 센티널 유지, ADR-S5 §2.1)
}

// 매직 넘버 금지 — 비트 값의 표면 정본
export global FormatFlags {
    out property <int> bold:          1;
    out property <int> italic:        2;
    out property <int> underline:     4;
    out property <int> strikethrough: 8;
    out property <int> highlight:     16;
    out property <int> oblique:       32;  // 예약

    // 표면 서식 판정의 유일한 경로
    pure public function has(flags: int, bit: int) -> bool {
        return Math.mod(flags, bit * 2) >= bit;
    }
}
```

### 6.2 판정 규칙 — `FormatFlags.has(flags, bit)`

> **계약 정정 (M5 구현 실측):** **Slint 에는 비트 AND 연산자(`&`)가 없다** — 파서가
> `expected ')'` 로 거부한다. 또한 바인딩에서 호출되는 함수는 `pure` 여야 한다
> (`Call of impure function` 컴파일 오류). 따라서 판정은 아래의 **모듈러 산술 함수**로 구현한다:
> `flags mod (2·bit) >= bit` (2ⁿ 비트 전용, `flags ≥ 0` 전제).

- 표면 판정은 **항상** `FormatFlags.has(<flags>, FormatFlags.<name>)` 형태로 쓴다.
- `&` 표기·숫자 리터럴 비교(`flags % 4`, `flags & 2`) 금지 — 소스 스캔 테스트로 강제한다(§9.2).

### 6.3 변환 지점

```rust
// pgml_editor/src/editor_adapter.rs
flags: span.flags.bits() as i32,
```

---

## 7. F5 — OBLIQUE 예약

- `FormatFlags::OBLIQUE` 는 **정의만 하고 사용하지 않는다**(현재 어떤 렌더러도 이 비트를 세우거나 읽지 않는다).
- ADR-004 G7(렌더러의 이탤릭 문자 치환 금지)과 정합한다: CJK 합성 경사는 **표시 계층의 렌더링 문제**이며 데이터 계층은 비트 예약만으로 충분하다.
- 도입 시점: synthetic oblique 렌더링을 실제로 구현하는 별도 ADR 착수 시.

---

## 8. `ActiveAttrs` 교체 (내부, 외부 비노출)

```rust
#[derive(Debug, Clone, Default)]
pub(crate) struct ActiveAttrs {
    flags: FormatFlags,
    color: Option<ColorVal>,
    open_tags: Vec<&'static str>,   // 기존 유지 — 닫기 검증 근거
}
```

**동결 규칙**

1. `apply_open` — `SpanAttr::{Bold, Italic, Underline, Strikethrough, Highlight}` → `flags.insert(...)`, `Color(c)` → `color = Some(c)`. `open_tags` push 순서는 **기존과 동일**.
2. `apply_close` — `None`(`[/TC]`) 은 `*self = default()`. 개별 닫기는 `open_tags` 역방향 탐색으로 검증 후 `flags.remove(...)` / `color = None`. 기존 정규화 매핑(`U`→`UL` 등) 유지.
3. `to_vec` — **출력 순서 고정:** `Bold, Italic, Underline, Strikethrough, Highlight, Color`. 이 순서는 렌더러 출력 문자열 순서에 직결되므로 변경 금지(기존 테스트 무수정 통과의 전제).

---

## 9. 검증 계약

### 9.1 필수 단위 테스트 (`pgml`)

| 테스트 | 단언 |
|---|---|
| 비트 연산 | `insert`/`remove`/`contains`/`bits`/`is_empty` 왕복, 미지정 비트 truncate |
| 신 포맷 왕복 | `serde_json` 직렬화 → `{"flags":N}` → 역직렬화 동등 |
| 구 포맷 수용 | `bold/italic/...` 5키 조립 결과 = 기대 비트 |
| 우선순위 | `flags` 와 구 키가 동시에 있으면 `flags` 우선 |
| `SpanData` 등가 | `PartialEq` 기반 왕복(기존 `span.rs` 테스트 유지·확장) |

### 9.2 소스 스캔 계약 테스트 (표면)

`pgml_editor/tests/` 에 다음을 고정한다.

1. `ui/types.slint` 의 `SpanData` 에 `bold:`·`italic:` 등 **bool 필드가 없다**.
2. `ui/types.slint` 에 `pure public function has(` 가 존재한다.
3. `editor.slint`·`components/table.slint` 의 서식 판정이 **전부** `FormatFlags.has(` 를 경유한다.
4. `&` 비트 연산자와 숫자 리터럴 마스킹이 표면 `.slint` 3파일에 **없다**.
5. `editor_adapter.rs` 가 `span.flags.bits()` 로 전달한다.

### 9.3 게이트 (각 단계 공통)

```
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

기준선: **389 passed / 0 failed**, clippy 경고 0. 단계별로 이 수치가 줄면 회귀다.

---

## 10. 완료 정의 (정직 기록 규칙)

| 항목 | 판정 |
|---|---|
| 코어·파서·소비처·표면 코드 변경 | 게이트 3종 통과 시 ✅ |
| 표면 **시각 동일성**(이탤릭·밑줄·취소선·강조가 이전과 같게 보이는지) | ⛔ **미검증 — `S4-8` GUI 수동 검증 승계** (`D-S8-5`). 에이전트는 완료 선언하지 않는다 |
| 구 JSON 수용 | 단위 테스트로만 검증(외부 데이터 실측 없음) |
| 문서 동기화 | `docs/API.md`·`MIGRATION_GUIDE.md`·`ARCHITECTURE.md` 개정 완료 시 ✅ |

---

## 11. F7 — git 원격·이력 정책 (1인 저장소)

### 11.1 원격 정규화 (선행 1회)

```sh
git remote rename PGML origin
git branch --set-upstream-to=origin/main main
git ls-remote origin refs/heads/main   # == git rev-parse main 확인
```

**되돌리기:** `git remote rename origin PGML` (추적 재설정 포함 자동 복구).

### 11.2 푸시 정책

1. **fast-forward 푸시만** 사용한다(`git push origin main`). 거부되면 `fetch` 후 통합 방식을 별도 승인받는다.
2. **이력 재작성**(rebase·squash·force-push)은 아래 3조건을 모두 만족할 때만 수행한다.
   - `git tag backup/pre-rewrite-YYYYMMDD` 로 백업 태그 생성
   - 사용자 명시 승인
   - `--force-with-lease` 사용(무조건 `--force` 금지)
3. 원격 복구가 필요한 경우(단일 저장소 전제): 백업 태그 시점으로 `git reset --hard` 후 force-with-lease 푸시 — 역시 명시 승인 대상이다.
4. 커밋 메시지 규칙: `type(scope): 요약` + 본문에 게이트 수치(실행 출력만)와 미검증 항목 1줄.

---

## 12. 실행 순서 (WIP=1 · 마일스톤별 독립 커밋)

| Milestone | 내용 | 산출물 | 게이트 |
|:--:|---|---|---|
| `M0` | git 원격 정규화 (F7) | 원격 `origin`, 추적 재설정 | `ls-remote` == `rev-parse` |
| `M1` | 본 ADR 확정 기록 + `docs/API.md`·`MIGRATION_GUIDE.md`·`ARCHITECTURE.md`·`LANGUAGE_SPEC.md` 개정 | `plans/`, `docs/` | 문서 링크·계약 정합 |
| `M2` | `FormatFlags` + `SpanData` 교체 + serde shim + 단위 테스트 | [`pgml/src/span.rs`](../pgml/src/span.rs:7) | `cargo test -p pgml` |
| `M3` | `ActiveAttrs` 교체 | [`pgml/src/parser/inline.rs`](../pgml/src/parser/inline.rs:12) | `cargo test -p pgml` |
| `M4` | 소비처 갱신 — `editor_adapter`·`wrap::same_style`·테스트 4종 | `pgml_editor/` | 전체 테스트 |
| `M5` | 표면 — `types.slint`·`editor.slint`·`components/table.slint` + 스캔 계약 테스트 | `pgml_editor/ui/` | 전체 + clippy 0 |
| `M6` | 마감 — 보드·원장 동기화, 커밋, FF 푸시 | `kanban.md`·`.ai/kanban.md`·`plans/project_backlog.md` | 3종 게이트 |

**의존성:** `M1 → M2 → M3 → M4 → M5 → M6` (M0 은 독립, 언제든 선행 가능).

```mermaid
flowchart LR
    M0["M0 원격 정규화"] --> M1["M1 명세 개정"]
    M1 --> M2["M2 FormatFlags + SpanData"]
    M2 --> M3["M3 ActiveAttrs"]
    M3 --> M4["M4 소비처 adapter wrap tests"]
    M4 --> M5["M5 표면 slint 3파일"]
    M5 --> M6["M6 마감 게이트 커밋 푸시"]
```

---

## 13. 리스크와 완화

| # | 리스크 | 완화 |
|:--:|---|---|
| R1 | 표면 시각 결과가 미묘하게 달라짐(마스킹 오류) | 스캔 계약 테스트(§9.2) + 기존 렌더 테스트 무수정 통과. 시각 확인은 `S4-8` |
| R2 | 구 JSON 조립 규칙 오해(`flags` 우선) | §4.2 우선순위를 단위 테스트로 고정 |
| R3 | `to_vec` 순서 변경으로 렌더 문자열 회귀 | §8.3 순서 동결 + 기존 테스트 무수정 통과 확인 |
| R4 | 미지정 비트 손실(구버전 → 신버전 데이터) | `from_bits_truncate` 정책 문서화(§3.3-2). 단일 저장소 전제 |
| R5 | `SpanData` 계약 변경이 외부 소비자 파급 | 저장소 내부 소비처만 존재(실측 7파일). `MIGRATION_GUIDE` 에 전환표 제공 |

---

## 14. 링크 점검 (작성 시점 실측)

| 참조 | 실측 |
|---|---|
| [`plans/italic_typestate_adr.md`](italic_typestate_adr.md) | 존재 (370줄, 제안 상태 — 본 문서가 확정 대체) |
| [`plans/adr003_formatflags_dashboard.html`](adr003_formatflags_dashboard.html) | 존재 (845줄) |
| [`pgml/src/span.rs:7`](../pgml/src/span.rs:7) | 존재 — `SpanData` 정의 |
| [`pgml/src/span.rs:99`](../pgml/src/span.rs:99) | 존재 — 구버전 JSON 테스트 |
| [`pgml/src/parser/inline.rs:12`](../pgml/src/parser/inline.rs:12) | 존재 — `ActiveAttrs` |
| [`pgml_editor/ui/types.slint:4`](../pgml_editor/ui/types.slint:4) | 존재 — Slint `SpanData` |
| [`pgml_editor/src/wrap.rs:71`](../pgml_editor/src/wrap.rs:71) | 존재 — `same_style` |
| [`pgml_editor/src/editor_adapter.rs:143`](../pgml_editor/src/editor_adapter.rs:143) | 존재 — 필드 매핑 |
| [`docs/API.md`](../docs/API.md) · [`docs/MIGRATION_GUIDE.md`](../docs/MIGRATION_GUIDE.md) · [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md) · [`docs/LANGUAGE_SPEC.md`](../docs/LANGUAGE_SPEC.md) | 존재 — M1 에서 개정 |
