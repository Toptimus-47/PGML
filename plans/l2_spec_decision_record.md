# L2 명세 정합 결정 기록 (Decision Record) — ✅ 실행 완료

> **상태:** 결정 확정 → 구현 7건 → 전구간 게이트 통과로 종결. 상세 결과는 §7.

> **결정 출처:** [`plans/l2_spec_conformance_dashboard.html`](l2_spec_conformance_dashboard.html) — 2026 세션에서 7카드 × 3선택지 제시 후 사용자 확정.
>
> **확정 결과:** `L2 1A 2A 3A 4A 5A 6A 7A` — **전 항목 A안(코드 수정, 명세 SSOT 유지)**.
>
> **원칙:** [`docs/LANGUAGE_SPEC.md`](../docs/LANGUAGE_SPEC.md)(ADR-004 정본)와 [`docs/API.md`](../docs/API.md)를 단일 진실로 두고 **구현을 명세에 맞춘다.** 명세 문구는 변경하지 않는다.

---

## 1. 결정 요약

| ID | 위반 | 심각도 | 결정 | 결과 |
|:---|:---|:--:|:--:|:---|
| `L2-1` | 코드 블록 내부 백틱(`) 이스케이프 소거 → 저장 시 원문 손실 | 높음 | **A** | 코드 수집 경로에서 이스케이프 분기 제거 |
| `L2-2` | 인라인 `[CD]` 오인식 → 본문에 쓰면 문서 전체 `UnclosedTag` | 높음 | **A** | 라인 시작 가드 + 비(非)라인시작 시 리터럴 텍스트 |
| `L2-3` | 인라인 `[H2]` 가 헤더 블록으로 승격 | 중간 | **A** | 라인 시작 가드 + 리터럴 텍스트 |
| `L2-4` | 색상명이 대문자로 정규화(`Named("RED")`), 테스트가 위반을 고정 | 중간 | **A** | 소문자 정규화 + 기존 단언 정정 |
| `L2-5` | `[h1]` 소문자에서 제목 추출 실패, 첫 줄이 아닌 전 줄 스캔 | 중간 | **A** | AST 첫 `Heading{level:1}` 기반 추출 |
| `L2-6` | 선행 공백 헤더가 유령 빈 Paragraph 생성 | 낮음 | **A** | 줄 선두 여백은 소프트 줄바꿈이 아니다 |
| `L2-7` | 주석 라인이 구분 공백 `InlineSpan` 을 남김 | 낮음 | **A** | 주석 라인 스킵 후 구분 공백 1회만 |

## 2. A안을 선택한 근거

1. **SBD 우선 원칙** — "구현이 명세와 다르면 구현 결함". 명세는 ADR-004로 이미 확정된 정본이며, 7건 모두 구현측 결함으로 판정되었다.
2. **사용자 피해가 명세 위반과 방향이 같다** — `L2-1`은 코드 원문 변형(데이터 손상), `L2-2`는 본문에 `[CD]` 를 쓸 수 없음(문서 전체 오류). B안(명세 개정)은 이 피해를 정본으로 굳힌다.
3. **회귀 위험이 낮다** — 7건 모두 렉서/파서 내부 판정 1~2줄 수준이며, 공개 API(함수 시그니처·AST 타입)는 불변이다. 데이터 구조 변경이 없다.
4. **SSOT 신뢰 회복** — `L2-4` 는 테스트가 위반을 고정한 사례다. A안은 코드·테스트·명세 3자를 다시 일치시킨다.

## 3. 측정 근거 (재현 가능)

리포지토리를 오염시키지 않도록 `/tmp` 프로브로 측정했다.

```sh
cargo build --workspace --all-targets
rustc --edition 2024 /tmp/pgml_spec_probe.rs \
  --extern pgml=target/debug/libpgml.rlib \
  -L dependency=target/debug/deps -o /tmp/pgml_spec_probe
/tmp/pgml_spec_probe
```

| ID | 입력 | 측정된 동작 (수정 전) | 명세 기대 |
|:---|:---|:---|:---|
| `L2-1` | `[CD]\nlet s = `[B]`;\n[/CD]` | `code: "let s = [B];"` (백틱 2개 소실) | `"let s = `[B]`;"` |
| `L2-2` | `코드 시작 [CD] 는 리터럴` | `Err(UnclosedTag{tag:"CD"})` | `Paragraph` (리터럴) |
| `L2-3` | `문장 중간 [H2] 는 리터럴` | `Paragraph` + `Heading{level:2}` | `Paragraph` 1개 |
| `L2-4` | `[C=Red]텍스트[/TC]` | `Color(Named("RED"))` | `Color(Named("red"))` |
| `L2-5` | `[h1] 소문자 헤더\n\n본문` | `title = ""` | `title = "소문자 헤더"` |
| `L2-6` | `   [H3] 들여쓴 헤더` | `Paragraph{"\n"}` + `Heading{3}` | `Heading{3}` 1개 |
| `L2-7` | `https://… // 보존\n// 진짜 주석\n본문` | span `" "` 2개 잔여 | 주석이 AST 에 기여하지 않음 |

## 4. 근본 원인과 수정 지점

| ID | 근본 원인 (파일:개념) | 수정 방향 |
|:---|:---|:---|
| `L2-1` | [`pgml/src/lexer/mod.rs`](../pgml/src/lexer/mod.rs) 코드 블록 수집 루프의 백틱 분기 | 코드 모드에서는 문자를 무조건 수집 |
| `L2-2` | `parse_tag` 의 `CD` 판정에 `is_line_start` 가드 부재 | 가드 추가 + 비라인시작이면 `Token::Text("[CD]")` |
| `L2-3` | `parse_tag` 의 `HeaderOpen` 판정에 가드 부재 | 가드 추가 + 비라인시작이면 리터럴 텍스트 |
| `L2-4` | `parse_color_attr` 가 `upper` 기반 값을 `Named` 로 반환 | `Named` 생성 지점에서 `trim().to_lowercase()` 정규화 |
| `L2-5` | [`pgml/src/lib.rs`](../pgml/src/lib.rs) `extract_title()` 문자열 `strip_prefix("[H1]")` | 파싱 결과 첫 `Heading{level:1}` 의 인라인 텍스트 사용 |
| `L2-6` | [`pgml/src/lexer/mod.rs`](../pgml/src/lexer/mod.rs) 소프트 줄바꿈 판정 | 논리적 줄 선두에서는 토큰 미생성(여백만 소비) |
| `L2-7` | [`pgml/src/parser/block.rs`](../pgml/src/parser/block.rs:283) 문단 이어붙임 구분 공백 | 주석 라인 스킵 후, 실제 내용 줄에서 1회만 삽입 |

### 공통 선행 변경 — "라인 시작" 정의 통일

`[H1]`/`[CD]`/`[TL]` 계열은 명세상 **"라인 시작(선행 공백 허용)"** 이 유효 조건이다. 종전 렉서는 `position == 0 || 앞이 '\n'` 이라는 **엄격** 판정을 썼기 때문에, 선행 공백이 있으면 태그로 인식되지 않았다(표 태그·헤더 공통). `L2-2`/`L2-3` 가드를 도입하려면 판정을 **논리적 줄 시작**(줄 내 앞부분이 모두 공백)으로 통일해야 하며, 이는 동시에 명세의 "선행 공백 허용"을 만족시킨다.

## 5. 검증 계약

각 항목은 다음 순서로 처리하고, 매 항목마다 전구간 게이트를 통과시킨다.

1. **위반 재현 테스트 선작성** (실패 확인)
2. 코드 수정
3. 재현 테스트 통과 + **전체 게이트 통과**
   `cargo build --workspace --all-targets && cargo test --workspace --all-targets && cargo clippy --workspace --all-targets -- -D warnings`

**기준선(수정 전):** 161 통과 / clippy 경고 0
**추가 예정:** 항목별 회귀 테스트 7건 + 기존 위반 고정 단언 2건 정정
- [`pgml/src/lexer/mod.rs`](../pgml/src/lexer/mod.rs) `test_code_block` — 백틱 소거를 고정 → 리터럴 보존으로 정정
- [`pgml/src/lexer/mod.rs`](../pgml/src/lexer/mod.rs) `test_colors` — `Named("RED")` → `Named("red")`

## 6. 범위 제외 (이번 결정에 포함되지 않음)

- 인라인 `[TL]`/`[TB]`/`[TBL]` 을 리터럴 텍스트로 바꾸는 문제 — 현행 [`test_table_open_tags_inline_not_recognized`](../pgml/src/lexer/mod.rs) 가 "SpanOpen 처리"를 명시적으로 규정하고 있어 별도 결정 대상이다.
- 표 셀 내부 구분자(탭) 리터럴 표기법 — 명세 §1.6.2 가 "현재 정의되어 있지 않습니다"로 유보한 항목.
- `pgml-pdf-004` (내장 압축 CJK 폰트) — Sprint 3 이월 백로그로 무관.

## 7. 구현 결과 (완료)

| ID | 수정 파일 | 수정 요지 | 회귀 테스트 |
|:---|:---|:---|:---|
| `L2-1` | [`pgml/src/lexer/mod.rs`](../pgml/src/lexer/mod.rs) | 코드 수집 루프의 백틱 이스케이프 분기 제거 | `lexer::tests::l2_1_code_block_backtick_is_literal` |
| `L2-2` | [`pgml/src/lexer/mod.rs`](../pgml/src/lexer/mod.rs) | `is_line_start` 가드 + 비라인시작 시 리터럴 `Token::Text` | `lexer::tests::l2_2_inline_code_block_tag_is_literal_text` |
| `L2-3` | [`pgml/src/lexer/mod.rs`](../pgml/src/lexer/mod.rs) | 헤더 판정에 동일 가드 + 리터럴 텍스트 | `lexer::tests::l2_3_inline_header_tag_is_literal_text` |
| `L2-4` | [`pgml/src/lexer/mod.rs`](../pgml/src/lexer/mod.rs) | `normalize_color()` 소문자 정규화 + 기존 단언을 `Named("red")` 로 정정 | `lexer::tests::l2_4_color_name_is_lowercased` |
| `L2-5` | [`pgml/src/lib.rs`](../pgml/src/lib.rs) | `extract_title()` 제거 → `first_heading_title(doc)` (AST 첫 `Heading{level:1}`) | `tests::l2_5_title_from_lowercase_h1_block`, `tests::l2_5_title_ignores_inline_h1_text` |
| `L2-6` | [`pgml/src/lexer/mod.rs`](../pgml/src/lexer/mod.rs) | 논리적 줄 선두에서는 `SoftLineBreak` 미생성(여백만 소비) | `parser::tests::l2_6_indented_heading_has_no_ghost_paragraph` |
| `L2-7` | [`pgml/src/parser/mod.rs`](../pgml/src/parser/mod.rs), [`pgml/src/parser/block.rs`](../pgml/src/parser/block.rs) | `skip_comment_lines()` 선행 소비 후 구분 공백 1회만 삽입 | `parser::tests::l2_7_comment_line_leaves_no_space_span` |

### 7.1 공통 전제 변경

`[H1]`/`[CD]`/`[TL]` 계열 판정을 **논리적 줄 시작**(줄 안 앞부분이 모두 공백)으로 통일했다. 명세의 "라인 시작(선행 공백 허용)"을 만족시키는 동시에 `L2-2`/`L2-3` 가드가 들여쓴 태그를 오탐하지 않게 하는 전제다. 인용문/목록/가로줄의 엄격 판정은 그대로 두어 변경 범위를 최소화했다.

### 7.2 검증 결과 (실측)

```
cargo build  --workspace --all-targets                → 성공
cargo test   --workspace --all-targets                → 169 통과 / 0 실패
   pgml 69 · pgml_editor 84 · integration 10 · italic 3 · mock 3
cargo clippy --workspace --all-targets -- -D warnings → 경고 0
```

- **기준선 대비:** 161 → 169 (신규 회귀 테스트 8건, `L2-5` 만 2케이스).
- **위반 고정 단언 정정 2건:** `test_code_block`(백틱 소거), `test_colors`(`Named("RED")`).
- **프로브 재측정(수정 후):** `[h1]` → 제목 `"소문자 헤더"` / 인라인 `[CD]`·`[H2]` → `Paragraph` 리터럴 / 코드 블록 백틱 보존 / `Named("red")` / 들여쓴 `[H3]` → `Heading` 단독 / 주석 라인 기여 0.
- **회귀 0 확인:** `ParseError` 5 variant 전트리거, G3 표 셀 개수(3·2), G5 `[TL 제목]` 비정본 거부 유지.

> **측정 함정 기록:** `cargo test`/`cargo clippy` 는 `target/debug/libpgml.rlib` 를 갱신하지 않는다. 프로브 재측정 전에 반드시 `cargo build --workspace --all-targets` 를 먼저 실행해야 하며, 그렇지 않으면 수정 전 결과가 나온다(실제로 1회 오판 발생).

### 7.3 남은 검증 (정직 기록)

GUI 실동작(커서 이동·복사·저장 왕복 체감)은 이번 수정 범위(렉서/파서 내부) 밖이며 `S4-8` 수동 체크리스트로 별도 수행한다. 특히 `L2-1` 의 사용자 관점 목표는 "저장 왕복 시 코드 무변형"이므로, 코드/표 편집 후 저장 시나리오를 `S4-8` ⑤·⑧ 항목과 함께 확인하는 것이 좋다.
