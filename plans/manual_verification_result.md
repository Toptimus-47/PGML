# 검사 판정 결과 스냅샷 (Manual Verification Result)

> **역할:** 완료 선언(`S4-8`)의 **근거**를 남기는 스냅샷 — 집계 · 항목별 판정 · 증거 목록.
> **상위 계약:** [`plans/verification_ledger_design.md`](verification_ledger_design.md) §8-9 · [`plans/manual_verification_criteria.md`](manual_verification_criteria.md) §3
> **정본 분리:** 항목 사실은 [`plans/manual_verification_ledger.json`](manual_verification_ledger.json), 판정 규칙은 [`plans/manual_verification_criteria.md`](manual_verification_criteria.md), 판정 과정은 대시보드 로컬 저장([`plans/manual_verification_dashboard.html`](manual_verification_dashboard.html)). **이 문서는 결과만** 담는다.

## 0. 이 문서의 지위

| 사실 | 근거 |
|---|---|
| 판정 **과정**은 저장소 산출물이 아니다 | 설계 원칙 5 — 판정은 개인 작업 기록이고 대시보드 localStorage 가 소유한다(`D5=A`) |
| 판정 **결과**의 근거는 저장소에 남는다 | 설계 `D7=A` — 완료 선언은 제3자가 재현할 수 있어야 한다 |
| 그래서 이 문서는 **스냅샷 1장**이다 | 완료 선언 시점의 집계를 고정한다. 이후 대장이 늘어나면 새 스냅샷을 추가하고 옛 스냅샷은 삭제하지 않는다 |

**현재 상태: 판정 진행 중 — 스냅샷 미확정.** 판정 가능 항목의 결과가 모이면 §2 이후를 채운다. 채우지 않은 표를 통과로 읽지 않는다(빈 칸은 "판정 없음"을 뜻한다).

---

## 1. 스냅샷 메타 (완료 선언 시 채운다)

| 항목 | 값 |
|---|---|
| 스냅샷 번호 | (예: `SNAP-1`) |
| 작성일 | `YYYY-MM-DD` |
| 기준 대장 | [`plans/manual_verification_ledger.json`](manual_verification_ledger.json) · `schema_version` = 2 |
| 대장 항목 수 | _(대장 `items` 길이 — 실행 출력에서 옮긴다. 손으로 세지 않는다)_ |
| 저장 키 | 대장의 `store_key` 값 |
| 게이트 실행 출력 | `cargo test --workspace` 결과 1줄 (예: `NNN passed / 0 failed / N ignored`) |
| 완료 선언자 | _(사용자 — 선언 권한은 사용자만 갖는다, `F4`)_ |

> **수치 규칙:** 개수는 **집계를 인용**한다(대장 `items` · 대시보드 요약 · 게이트 실행 출력). 이 문서에 손으로 센 숫자를 적지 않는다 — 대장이 늘면 조용히 틀린 값이 된다(원장 운영 규칙 3: 수치·인용은 실행 출력만).

---

## 2. 도메인별 집계 (대시보드 요약에서 그대로 옮긴다)

| 도메인 | 판정 대상 | 통과 | 실패 | 판정 불가(`measure: harness`) | 제외(`status: retired`) |
|---|:--:|:--:|:--:|:--:|:--:|
| `ED` 편집 동작 | | | | | |
| `RD` 렌더·타이포 | | | | | |
| `SC` 스크롤·레이아웃 | | | | | |
| `IO` 파일·세션 | | | | | |
| `EX` 내보내기 | | | | | |
| `SF` 표면·접근성 | | | | | |
| `PF` 성능 | | | | | |
| `MS` 측정 자산 | | | | | |
| **합계** | | | | | |

> **집계 규칙:** ① `판정 불가`(하네스 미도입 · `D-S8-5=A`)는 **통과로 세지 않는다** ② `retired` 는 판정 대상에서 제외하되 행은 남긴다(삭제 금지) ③ `판정 대상` = 통과 + 실패만(불가·제외 제외).

---

## 3. 판정 불가 · 제외 목록

| 구분 | 항목 | 사유 |
|---|---|---|
| 판정 불가 | `MV-MS-01` · `MV-MS-02` · `MV-MS-03` | `measure: harness` — GUI 하네스 미도입(`D-S8-5=A`). Track B 승인 시 `auto` 승격 후 재판정 |
| 제외 | `MV-ED-04` | `status: retired` — 초기 결함 전제 소멸(현행 툴바가 속성별 닫기 태그를 생성). 번호 재사용 금지 |

> 이 목록은 대장의 `measure`/`status` 에서 기계적으로 나온다 — 대장이 바뀌면 이 표도 바뀐다. 판정 불가를 "통과" 로 옮겨 적지 않는다.

---

## 4. 결함 판정 (`risk: defect`) 결과

| 항목 | 판정 | 증거 | 후속 카드 |
|---|:--:|---|---|
| `MV-ED-14` 표 행·열 추가 후 Undo | | | |
| `MV-ED-15` 표 행 삭제 후 Undo | | | |
| `MV-RD-02` 밑줄·취소선 장식선 정렬 | | | |
| `MV-SC-02` 활성 라인 전환 시 세로 레이아웃 불변 | | | |

> **규칙:** `risk: defect` 는 "현재 코드에 결함이 있을 것으로 의심" 이라는 뜻이다([기준서](manual_verification_criteria.md) §1.1). **통과하면 오히려 기록을 의심한다** — 결함 카드가 실제로 해소됐는지 코드 이력을 확인하고, 해소됐다면 `risk` 재판정 사유를 대장 `note` 에 남긴다.

---

## 5. 항목별 판정 표 (판정된 항목만 행을 추가한다)

| 항목 | 판정 | 증거 파일 | 판정일 |
|---|:--:|---|---|
| _(예: `MV-ED-01`)_ | _(통과/실패)_ | _(예: `screenshot/MV-ED-01.png`)_ | `YYYY-MM-DD` |

> **증거 규칙:** 통과 기록에는 증거가 있어야 한다([기준서](manual_verification_criteria.md) §3 규칙 4). 증거 파일명은 `<MV-ID>` 를 포함한다(스크린샷 `screenshot/<MV-ID>.png`, 수치 로그 `log/<MV-ID>-<slug>.txt`) — 파일명과 항목 ID 가 어긋나면 어느 판정의 증거인지 알 수 없다.

---

## 6. 실패 항목 후속

| 항목 | 실패 증상 | 후속 카드 | 상태 |
|---|---|---|---|
| | | | |

> 실패는 숨기지 않는다 — 실패 항목이 남아 있으면 완료 선언을 하지 않는다. 결함으로 확정되면 대장 `risk` 를 `defect` 로 올리고 후속 카드를 만든다.

---

## 7. 완료 선언 체크리스트

- [ ] 대장 `gaps` 가 0 이다(명시되지 않은 결손이 없다 — [설계](verification_ledger_design.md) §6.2)
- [ ] 드리프트 검사 1~5 가 기본 게이트에서 통과한다(검사 1·2·3·5: [`manual_verification_ledger_test.rs`](../pgml_editor/tests/manual_verification_ledger_test.rs) · 검사 4: [`manual_verification_dashboard_test.rs`](../pgml_editor/tests/manual_verification_dashboard_test.rs))
- [ ] 판정 대상 전건이 통과 또는 실패로 확정됐다(미판정 칸 0)
- [ ] 판정 불가 항목이 통과로 세어지지 않았다
- [ ] 실패 항목이 후속 카드로 이관됐다
- [ ] 게이트 실행 출력이 §1 에 기록됐다
- [ ] 완료 선언자가 사용자다(`F4`)

> 이 체크리스트가 전부 채워지는 시점이 `S4-8` 의 `[Done]` 전이 시점이고, 그 근거가 이 문서다.
