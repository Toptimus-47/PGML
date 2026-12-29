# Sprint 10 준비 — 원장 정합 + 레이아웃 수정분 등재

> **상위 계약:** [`plans/verification_ledger_design.md`](verification_ledger_design.md) · 원장 운영 규칙([`plans/project_backlog.md`](project_backlog.md:274))
> **선행 산출물:** [`plans/mola_rendering_fix_report.md`](mola_rendering_fix_report.md) (확정 결함 6건 + R3·R1 트랙) · [`plans/remaining_work_plan.md`](remaining_work_plan.md) (D1=A · D2=b)
> **범위:** 이번 수정분(19파일)에 대해 **원장이 무엇을 더 요구하는가**를 확정하고, Sprint 10 카드로 분해한다.

---

## 1. 원장 관점에서 지금 비어 있는 것 (근거)

| # | 사실 | 근거 |
|:--:|---|---|
| 1 | **`MV-SC-07` 의 기록이 이미 낡았다** | note 가 `content-gutter = (flickable.width − 최대폭) / 2` 와 `layout_contract_test.rs:25` 를 인용한다. 이번 수정으로 공식이 `(flickable.width − content-width) / 2` 로 바뀌고 테스트도 이동·추가됐다 → **원장 드리프트**(운영 규칙 3: 수치·인용은 실행 출력만) |
| 2 | **신규 표면 7건이 대장에 없다** | 각주 인라인 본문 표시 · 표 셀 오버플로 · 코드 언어 라벨 · 색 해석(HEX/CMYK/명명색) · H4~H6 위계 · 폭 기반 래핑 예산 · 산출물 색 표기. 대장 `RD/SC/EX` 항목 어디에도 해당 판정이 없다(설계 원칙 3: 명시되지 않은 결손은 검사 실패) |
| 3 | **대시보드가 낡았다** | 대장이 정본이고 대시보드는 **생성물**이다. 대장을 고치면 `manual_verification_dashboard_test` 의 **검사 4** 가 실패한다 → 재생성 필수 |
| 4 | **판정 규칙 정본 파일이 없다** | 설계 §5 는 `plans/manual_verification_criteria.md`(어휘·환경·증거 요건·승격 절차)를 SSOT 로 지정했으나 저장소에 없다(`plans/` 실측: ledger·schema·template·dashboard 만 존재) |
| 5 | **커밋 경계가 비어 있다** | 원장 규칙 6(커밋 경계 = 완료 경계). 현재 19파일 수정 + 신규 4파일이 **미커밋** → `[Done]` 전이 불가. 분할 커밋 계약을 `CMT` 절에 적어야 한다 |

### 예약 번호 (append 전용 · 설계 §3.1)

현재 최대: `ED-43` · `RD-08` · `SC-08` · `IO-06` · `EX-04` · `SF-08` · `PF-05` · `MS-03`
→ 이번 카드는 **`RD-09~13` · `SC-09` · `EX-05`** 를 순서대로 append 한다(다른 도메인은 손대지 않는다).

---

## 2. 원장 작업 목록

### 2.1 갱신 1건 — `MV-SC-07` (본문 최대 폭 클램프)

| 필드 | 현재 | 개정안 |
|---|---|---|
| `fail_if` | 줄 길이가 창 폭을 따라 무한정 늘어나거나 여백이 한쪽으로 치우치면 실패 | 위 + **"창을 넓혔는데 본문이 오히려 좁아지면 실패"** (이중 차감 회귀가 이 형태로 나타났다 — 1664px 창에서 256px) |
| `steps` | 창 확장 → 여백 관찰 → 축소 | 위 + **"1600px 이상으로 넓힌 뒤 본문 폭이 960px 로 유지되는지 확인"** |
| `note` | `content-gutter = (flickable.width − 최대폭) / 2` · `layout_contract_test.rs:25` | 공식 `content-width = min(content-max-width, flickable.width − 16)` / `content-gutter = (flickable.width − content-width) / 2` 로 정정. 자동 검증에 `content_gutter_is_not_subtracted_twice` 추가 인용 |

> Why 개정인가(신규 항목 분리 아님): 판정 대상(넓은 창에서 줄 길이 유지)이 같다. 설계 원칙 1(항목은 한 번만 쓴다)에 따라 같은 대상을 두 레코드로 쪼개지 않는다.

### 2.2 신규 7건 (append 초안)

공통 필드: `env = { profile: "both", viewport: "1280x800", dpi: "100", locale: "ko", fonts: "system" }` · `status: "active"` · `measure: "manual"` · `ledger_ref: "S10-1"` · `source: ["MOLA-FIX"]`

| ID | title | steps (요약) | expect | fail_if | evidence |
|---|---|---|---|---|---|
| `MV-RD-09` | 각주 마커와 본문이 참조 위치에 함께 보임 | `본문[fn]각주 내용[/fn]` 입력 → 비활성 상태로 확인 | 참조 위치에 상단첨자 `[1]` 이 보이고 그 뒤에 각주 본문이 이어 보인다 | 마커가 사라지거나 본문이 보이지 않으면 실패(문서 끝 섹션에만 있으면 실패) | `screenshot/MV-RD-09.png` |
| `MV-RD-10` | 코드 블록에 `[python]` 같은 언어 라벨이 코드로 보이지 않음 | `[CD python]` + 코드 2행 + `[/CD]` 입력 → 비활성 상태 확인 | 코드 패널 첫 줄이 실제 코드다 | `[python]` 문자열이 코드 첫 줄로 보이면 실패 | `screenshot/MV-RD-10.png` |
| `MV-RD-11` | 표 셀 텍스트가 열 구분선·표 테두리를 넘지 않음 | 3열 표에 긴 셀 값 입력 → 창을 1280px·900px 로 각각 확인 | 셀 텍스트가 자기 열 안에서 잘리고 이웃 열·구분선을 침범하지 않는다 | 텍스트가 열 구분선을 관통하거나 표 우측 테두리 밖으로 칠해지면 실패 | `screenshot/MV-RD-11.png` |
| `MV-RD-12` | 색 해석이 화면에 반영 (HEX 3/6자리 · CMYK · 명명색) | `[C=#175]`·`[C=#087F68]`·`[HEX(61449A)]`·`[C(0,75,90,20)]`·`[C=green]`·`[C=orange]` 를 각각 한 줄씩 입력 | 각각 지정한 색으로 보인다 — 검정 폴백은 표에 없는 이름에만 적용된다 | 값이 잘못된 것도 아니면서 검정으로 보이면 실패 | `screenshot/MV-RD-12.png` |
| `MV-RD-13` | `[H4]`~`[H6]` 이 본문과 구분되는 위계로 보임 | H1~H6 를 연속 입력 → 비활성 상태 확인 | H1>H2>H3>H4>H5>H6 순으로 크기가 줄고 H4~H6 이 본문보다 크다 | H4·H5·H6 이 본문과 같은 크기로만 보이면 실패 | `screenshot/MV-RD-13.png` |
| `MV-SC-09` | 좁은 창에서도 래핑 행이 컨테이너를 넘지 않음 | 창을 1280px → 700px → 480px 로 줄이며 긴 한글 문단 관찰 | 줄바꿈이 창 폭에 맞춰 다시 계산되어 행이 컨테이너 밖으로 나가지 않는다 | 행이 컨테이너를 넘거나 이웃 행·수직 구분선 위로 칠해지면 실패 | `screenshot/MV-SC-09.png` |
| `MV-EX-05` | 산출물 색 표기가 유효 (`##`·`cmyk(` 없음) | 색 지정 문서를 HTML·PDF·Markdown 으로 내보내기 | HEX 는 `color:#087F68` 형식, CMYK 는 `rgb(…)` 로 변환되어 반영된다 | `##` 이중 접두나 `cmyk(` 문자열이 산출물에 남으면 실패 | `screenshot/MV-EX-05.png` |

각 항목 `note` 에 **자동 검증 범위**를 1줄 병기한다(기존 항목 관례):
`MV-RD-09` → `render_fidelity_test`(본문 부착·마커 불변식), `MV-RD-10` → `code_block_language_label_is_not_code_text`,
`MV-RD-12` → `render_fidelity_test`(HEX 3/6·CMYK) + `named_color_consistency_test`(명명색 3경로),
`MV-EX-05` → `named_color_consistency_test`(HTML 위임).

### 2.3 대시보드 재생성

```text
cargo test -p pgml_editor --test manual_verification_dashboard_test -- --ignored --nocapture
```

대장을 고친 뒤 **반드시** 실행한다. 산출물 `plans/manual_verification_dashboard.html` 이 갱신되고, 이어서 일반 게이트의 **검사 4**(대시보드 == 대장)가 통과해야 한다.

### 2.4 판정 규칙 정본 신설 — `plans/manual_verification_criteria.md`

설계 §5 가 지정한 SSOT 인데 저장소에 없다. 최소 4절로 만든다: ①어휘(`risk`/`measure`/`status` 값의 의미와 판정 가능 조건) ②환경(`env` 5필드 기본값) ③증거 요건(`evidence` 파일명 규칙, 스크린샷 해상도) ④승격·이관 절차(`measure: harness` → `auto` 전환 조건, `retired` 판정, 번호 예약 갱신).
**금지:** 항목 목록 복제(설계 §5 표의 "쓰면 안 되는 것" 열).

---

## 3. Sprint 10 카드 분해

| ID | 계약 단위 항목 | 게이트 | 선행 |
|:--:|---|---|---|
| `S10-1` | 원장 갱신 — `MV-SC-07` 개정 + 신규 7건 append(RD-09~13·SC-09·EX-05) + 스키마 적합 확인 | 대장 JSON 파싱 + `manual_verification_dashboard_test`(검사 1~3) | 없음 |
| `S10-2` | 대시보드 재생성 + 검사 4 통과 | `--ignored` 재생성 → 일반 게이트 | `S10-1` |
| `S10-3` | `plans/manual_verification_criteria.md` 작성 + 설계 §5 링크 정합 | `cargo test --workspace` | 없음(병렬 가능) |
| `S10-4` | 커밋 경계 정리 — 이번 수정분을 `CMT` 절 형식(코드 커밋 / 문서 커밋 분리, 각각 독립 revert 가능)으로 확정 | 게이트 재실행 후 커밋 | `S10-1~3` |
| `S10-5` | 원장·로드맵 등재 — `plans/project_backlog.md` 에 Sprint 10 절 추가, `plans/sprint_roadmap.md` 개요 행 추가, `kanban.md` 후보 등재 | 링크 위생 스윕(규칙 5) | `S10-4` |
| `S10-6` | (차단) 목록 화면 카드·미리보기 — R2-1~R2-3, D2=b | 소스 확보 후 재산정 | 외부 |

**전체 게이트(기존 관례):** `cargo build --workspace` · `cargo test --workspace` · `cargo clippy --workspace --all-targets -- -D warnings` (경고 0)

---

## 4. 결정 사항

| ID | 질문 | 권장안 | 근거 |
|:--:|---|---|---|
| `D-L1` | 신규 항목을 7건으로 확정할까, 아니면 색 2건(RD-12 화면 / EX-05 산출물)을 1건으로 병합할까 | **7건 유지** | 화면(RD)과 내보내기(EX)는 판정 환경·증거가 다르다. 병합하면 한쪽만 통과한 상태를 대장이 표현하지 못한다 |
| `D-L2` | `MV-SC-07` 를 개정할까, 신규 항목으로 분리할까 | **개정** | 판정 대상이 같다(넓은 창에서 줄 길이 유지). 설계 원칙 1 위반 회피 |
| `D-L3` | `criteria.md` 를 이번 스프린트에 포함할까 | **포함(S10-3)** | 설계 §5 가 SSOT 로 지정했는데 파일이 없으면 대장의 `risk`/`measure` 어휘가 해석 불가 상태로 남는다 |
| `D-L4` | 새 항목 `measure` 를 `manual` 로 둘까 `auto` 로 올릴까 | **`manual` + note 에 자동 범위 병기** | 자동 테스트는 렌더 결과(AST→모델)를 검증하고, **화면 픽셀**은 검증하지 못한다(기존 항목 관례와 동일) |

---

## 5. 리스크

| ID | 리스크 | 완화 |
|:--:|---|---|
| `RL1` | 대장 JSON 은 architect 모드에서 편집 불가(확장자 제약) | `S10-1` 을 code 모드로 실행. 이 문서의 초안 표를 그대로 옮긴다 |
| `RL2` | 대시보드 재생성을 빠뜨리면 **검사 4** 로 게이트가 깨진다 | `S10-2` 를 `S10-1` 직후 카드로 고정(같은 커밋에 묶는다) |
| `RL3` | 스키마 `additionalProperties: false` — 초안에 없는 키를 넣으면 파싱 실패 | 허용 키만 사용: `id·domain·title·source·ledger_ref·risk·measure·env·steps·expect·fail_if·evidence·status·note`. `legacy` 는 새 항목에 넣지 않는다(구 ID 없음) |
| `RL4` | 링크 위생(규칙 5) — `.local_data`·`Documents/` 를 클릭 링크로 쓰면 위반 | 보고서·계획에서 `.local_data` 는 인라인 코드 + `로컬 전용` 표기만 |
| `RL5` | 커밋 전 `[Done]` 전이 금지(규칙 6) | `S10-4` 를 `S10-1~3` 뒤에 직렬 배치 |

---

## 6. 완료 기준

1. 대장이 92항목(RD 13 · SC 9 · EX 5)이고 스키마 검사를 통과한다.
2. `manual_verification_dashboard.html` 이 재생성되어 **검사 4** 가 통과한다.
3. `plans/manual_verification_criteria.md` 가 존재하고 설계 §5 링크가 유효하다.
4. 게이트 3종 통과 + 이번 수정분이 `CMT` 절 계약대로 커밋되어 `[Done]` 전이가 가능하다.
5. `[Blocked]` 1건(목록 화면)이 사유와 함께 원장에 남아 있다.
