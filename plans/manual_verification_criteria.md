# 검사 판정 기준서 (Manual Verification Criteria)

> **역할:** 판정 **규칙**의 정본 — 어휘 · 환경 · 증거 요건 · 승격·이관 절차.
> **상위 계약:** [`plans/verification_ledger_design.md`](verification_ledger_design.md) (§4 스키마 · §6 커버리지 · §7 드리프트 검사)
> **정본 분리:** 항목 사실은 [`plans/manual_verification_ledger.json`](manual_verification_ledger.json) 하나, 표현은 [`plans/manual_verification_dashboard.template.html`](manual_verification_dashboard.template.html), 이 문서는 **규칙만** 담는다.

## 0. 이 문서가 담지 않는 것

- **항목 목록·항목별 기대 결과** — 대장(`items`)이 정본이다. 여기 복제하면 두 곳이 갈린다(설계 §5 "쓰면 안 되는 것").
- **통과/실패 기록** — 대시보드 로컬 저장이 소유한다(설계 원칙 5: 대장은 판정 결과를 담지 않는다). 완료 선언 시점의 집계·판정·증거는 [`plans/manual_verification_result.md`](manual_verification_result.md) 스냅샷이 소유한다(설계 §8-9).
- **스키마 형식** — [`plans/manual_verification_ledger.schema.json`](manual_verification_ledger.schema.json) 이 정본이다.

---

## 1. 어휘 (닫힌 집합)

세 필드는 정의된 값만 쓴다(설계 §7 검사 5: 어휘 고정).

### 1.1 `risk`

| 값 | 뜻 | 판정 가능 조건 |
|---|---|---|
| `verify` | 계약 준수를 확인하는 통상 검증 | 절차를 그대로 수행하고 기대대로면 통과 |
| `defect` | 현재 코드에 결함이 있을 것으로 **의심** | 실패가 예상된다 — 통과하면 오히려 기록을 의심한다 |

### 1.2 `measure`

| 값 | 뜻 | 판정 가능 조건 |
|---|---|---|
| `manual` | 사람이 화면·산출물을 육안 확인 | GUI(또는 뷰어) 실행이 가능해야 한다 |
| `harness` | 전용 측정 하네스 없이는 판정 불가 | 하네스 미도입(`D-S8-5=A`) 동안 **판정 차단** — note 에 차단 사유를 적는다 |
| `auto` | 기본 게이트의 자동 테스트가 판정을 대신한다 | 기본 게이트(`cargo test --workspace`)에서 실행되는 테스트가 있어야 한다 |

**규칙**

1. `auto` 승격 근거는 **기본 게이트에서 실행되는** 테스트뿐이다. `#[ignore]` 하네스는 근거가 아니다(그 경우 `harness` 유지).
2. 자동 테스트가 **AST→모델까지만** 검증하고 화면 픽셀은 검증하지 못하면 `auto` 로 올리지 않는다 — `manual` 유지 + `note` 에 자동 검증 범위를 병기한다(S10-1 신규 7건이 이 관행을 따른다).
3. 대장에 `auto` 항목이 0건인 상태는 결함이 아니라 **현행 기록**이다(하네스 미도입).

### 1.3 `status`

| 값 | 뜻 | 요건 |
|---|---|---|
| `active` | 판정 대상 | — |
| `retired` | 폐기 | `note` 에 폐기 사유 + 대체 항목 ID. **레코드 삭제 금지**, 번호 재사용 금지 |

폐기 항목의 증거 파일명은 `-retired` 접미를 붙여 현행 증거와 구분한다(실측 예: `MV-ED-04-retired.png`).

### 1.4 실측 분포 (S10-1 완료 시점)

`risk` verify 88 / defect 4 · `measure` manual 89 / harness 3 / auto 0 · `status` active 91 / retired 1

---

## 2. 환경 (`env` 5필드)

| 필드 | 값 예 | 기본값 | 의미 |
|---|---|---|---|
| `profile` | `both` · `debug` · `release` | `both` | 측정 프로파일. 성능 항목은 `release` 명시 |
| `viewport` | `1280x800` | `1280x800` | 창 크기(논리 px) |
| `dpi` | `100` | `100` | 배율 |
| `locale` | `ko` | `ko` | UI 언어 |
| `fonts` | `system` | `system` | 폰트 소스 |

**규칙:** 기본값과 다르면 그 이유를 `note` 또는 `steps` 에 적는다. `viewport` 는 복수 지정을 허용한다(실측 예: `1024x768 / 1280x800 / 1920x1080` — 레이아웃 항목 1건).
실측 분포: `profile` both 87 / release 5 · `dpi`·`fonts` 전건 기본값.

---

## 3. 증거 요건 (`evidence`)

| 종류 | 경로 규칙 | 실측 |
|---|---|---|
| 스크린샷 | `screenshot/MV-<DOMAIN>-<NN>.png` (폐기 시 `-retired` 접미) | 90건 |
| 수치 로그 | `log/MV-<DOMAIN>-<NN>-<slug>.txt` | 2건 |

**규칙**

1. 스크린샷은 **판정 대상을 화면에 담아** 자른다 — 창 전체 캡처는 실패 지점을 흐린다.
2. `threshold` 가 있는 항목은 수치 로그를 증거로 쓴다.
3. `threshold` 는 `value`·`unit`·`tolerance` **3요소를 모두** 채운다(설계 §4.2). 실측 예: `MV-PF-03` = 150ms ±0 · `MV-MS-01` = 1px ±0.
4. 증거 파일이 없어도 판정은 진행할 수 있지만, 통과 기록에는 증거가 있어야 한다(대시보드 로컬 저장).

---

## 4. 승격 · 이관 · 갱신 절차

### 4.1 항목 추가 (append 전용)

1. 도메인 **예약 번호** 확인 — 설계 §3.1 의 "현재 예약 시작점" 표(이 문서 §4.6 실측 포함).
2. 대장 `items` 의 **해당 도메인 블록 끝**에 삽입한다. 대장은 손 형식(도메인 배열·`env` 한 줄)이므로 **자동 재직렬화 금지** — `json.dumps` 로 다시 쓰면 파일 전체가 재포맷되어 항목 단위 diff 가 사라진다.
3. 키는 필수 12필드 + 선택(`ledger_ref`·`legacy`·`threshold`·`note`)만 쓴다(`additionalProperties: false`).
4. `legacy` 는 **전역 유일**해야 한다 — 새 항목에는 넣지 않는다(구 ID 가 없다).
5. 대장 수정 직후 **대시보드 재생성**(§4.5)까지 같은 카드에서 한다.

### 4.2 갱신 (드리프트 정정)

- 인용(테스트 이름·공식·경로)이 바뀌면 그 항목의 `note` 를 즉시 정정한다(원장 운영 규칙 3: 수치·인용은 실행 출력만).
- **라인 번호 인용을 피한다** — 리팩터마다 드리프트한다. `MV-SC-07` 이 실제 사례다(거터 공식과 `:25` 인용이 낡아 S10-1 에서 개정).
- 판정 대상이 같은데 증상만 추가됐다면 **신규 항목을 만들지 않고 `fail_if` 를 확장**한다(설계 원칙 1: 항목은 한 번만 쓴다).
  예: S10-1 은 `MV-SC-07` 에 "창을 넓혔는데 본문이 좁아지면 실패" 를 추가하고, 대신 표 셀 오버플로·각주 등 **판정 대상이 다른** 7건만 신규로 등재했다.

### 4.3 `measure` 승격 (harness → auto)

세 조건을 모두 만족할 때만 올린다.

1. 기본 게이트에서 실행되는 자동 테스트가 있다.
2. 그 테스트가 항목의 `expect`/`fail_if` 를 **실제로 판정**한다(고장 주입 시 실패해야 한다).
3. `note` 에 테스트 이름 + 파일 링크를 적는다.

**현재 차단:** `MV-MS-01`~`MV-MS-03` — 하네스 미도입(`D-S8-5=A`) 유지 중.

### 4.4 폐기 (retired)

레코드 삭제 금지. `status: "retired"` + `note` 사유·대체 ID. `legacy` ID 는 그대로 보존(전역 유일 규칙). 번호 재사용 금지.

### 4.5 대장 변경 후 필수 후속

```text
cargo test -p pgml_editor --test manual_verification_dashboard_test -- --ignored --nocapture   # 대시보드 재생성
cargo test --workspace                                                                        # 드리프트 검사 1·2·3·4·5 포함
```

재생성을 빠뜨리면 검사 4(대시보드 == 대장)가 기본 게이트에서 실패한다 — 조용히 지나갈 수 없다.
검사 1·2·3·5 는 [`plans/manual_verification_ledger_test.rs`](../pgml_editor/tests/manual_verification_ledger_test.rs) 가 소유한다(검사 4 는 대시보드 테스트 파일).

### 4.6 현재 규모 · 다음 예약 번호 (실측, S10-1 완료 시점)

| 항목 | 값 |
|---|---|
| 항목 수 | **92** — ED 43 · RD 13 · SC 9 · IO 6 · EX 5 · SF 8 · PF 5 · MS 3 |
| `gaps` | 0 |
| 다음 예약 번호 | ED-44 · RD-14 · SC-10 · IO-07 · EX-06 · SF-09 · PF-06 · MS-04 |

> 설계 §6.3 의 커버리지 매트릭스 표는 `S9A-3`·`S9A-4` 완료 시점의 실측(85)을 기록한 이력이다. 현재 수치는 이 절이 정본이다.
