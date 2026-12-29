# 검사 대장 통합 설계 (Verification Ledger Design)

> **상태:** 설계 제안 — 사용자 승인 대기. 착수 전 `D1`~`D6` 확정이 필요하다.
> **상위 계약:** [`plans/project_backlog.md`](project_backlog.md) `S4-8`(`[Carried]`) · `WS7-21`/`WS7-25`/`WS7-26`(`[To Do]`)
> **대체 대상:** [`plans/manual_verification_dashboard.html`](manual_verification_dashboard.html) 의 `DATA` 31항목 (v1)
> **범위:** 검사 대장의 **ID 체계 · 레코드 스키마 · SSOT 배치 · 커버리지 매트릭스 · 드리프트 강제 수단**.
> 항목별 판정 절차의 실제 이관 작업은 이 설계 승인 후 별도 카드로 수행한다.

---

## 1. 문제 정의 (실측 근거)

검사 대장이 현재 **두 벌로 갈라져 서로 다른 범위를 말한다.**

| 대장 | 위치 | 항목 수 | 성격 |
|---|---|:--:|---|
| Sprint 4 시나리오 | `Documents/Sprint4_GUI_Test_Scenarios.md` (**로컬 전용 · 저장소 미수록**) | **47** | `TS-1-1`~`TS-7-6` 개별 ID + 절차/기대/실패 판정 4열 |
| 검사 대시보드 | [`plans/manual_verification_dashboard.html`](manual_verification_dashboard.html) | **31** | `V1-1`~`V7-3` 개별 ID + 절차/기대 + `risk` |

원장은 `S4-8` 을 "47항목, 완료 선언은 사용자만"으로 적어 두었으나([`project_backlog.md`](project_backlog.md:76)), 47항목을 판정할 대장은 저장소에 없다. 대시보드 `DATA` 를 `TS` 스위트와 대조한 결과:

| 스위트 | 항목 수 | 대시보드 대응 | 상태 |
|---|:--:|---|---|
| `TS-1` Undo/Redo | 13 | 없음 | **결손 13** |
| `TS-2` 디바운싱 | 4 | `V7-3` 1건만 부분 대응 | 결손 3 |
| `TS-3` 네비게이션 | 5 | 없음 | **결손 5** |
| `TS-4` 찾기 | 8 | 없음 | **결손 8** |
| `TS-5` 치환 | 7 | 없음 | **결손 7** |
| `TS-6` 이탤릭 | 4 | `V2-1` 이 6-1·6-2 만 커버 | 결손 2 |
| `TS-7` 회귀 | 6 | `V4-1`·`V4-2`·`V5-*`·`V2-3`·`V2-4` 부분 | 결손 2 |

**결손 40항목**(전면 미커버) — 편집 핵심 스위트 4종(Undo/Redo 13 · 네비게이션 5 · 찾기 8 · 치환 7 = 33)이 대시보드 재편성 과정에서 통째로 빠졌고, `TS-2` 3 · `TS-6` 2 · `TS-7` 2 가 추가로 미커버다. 부분 대응은 7항목이다.

> **정정 기록:** 초안은 결손을 33으로 적었으나, 항목 수준 대조에서 `TS-6-3`·`TS-6-4` 와 `TS-7-4`·`TS-7-6` 이 미커버임을 확인해 **40** 으로 정정했다. 실측 기록은 [`plans/manual_verification_ledger.json`](manual_verification_ledger.json) `gaps` 의 합계와 일치한다.

### 1.1 결손 외 4건의 구조적 결함

1. **`V1-4` 는 이미 해소된 항목이다.** 대시보드는 "UI 가 항상 `[/TC]` 만 생성하면 결함 후보"라고 적어 두었으나, 현재 툴바는 속성별 닫기 태그를 쓴다 — [`on_bold_requested`](../pgml_editor/src/handlers/mod.rs:646) 가 `[/B]`, 이어서 `[/UL]`·`[/CL]`·`[/HL]`·`[/C]` 를 각각 사용한다([`handlers/mod.rs`](../pgml_editor/src/handlers/mod.rs:644)).
2. **`TS` 쪽도 낡았다.** `TS-1-7` 의 기대 결과는 `[B][/TC]` 삽입인데 현행 계약은 `[B][/B]` 다([`handlers/edit.rs`](../pgml_editor/src/handlers/edit.rs:711) `toggle_at_caret_inserts_empty_pair`). 따라서 복원은 "그대로 되살리기"가 아니라 **계약 정합 후 복원**이다.
3. **완료 기록이 없는 승계처를 가리킨다.** `WS7-22`·`WS7-23`·`WS7-24` 는 완료 기록에 "`S4-8` 승계"라고 적었지만, 대시보드에는 서식 진입점 7종·본문 최대 폭·서식 묶음 접기·`Ctrl+B` 토글에 해당하는 항목이 없다(포커스 링만 `V6-5` 가 부분 커버).
4. **`TS-6-3` 은 기대 결과가 계약과 정반대다.** Sprint 4 시나리오는 한글 이탤릭이 "기울지 않음"을 기대하지만, 현행 표시 계층은 비라틴 이탤릭에 합성 경사(`OBLIQUE`)를 적용한다([`editor_adapter.rs`](../pgml_editor/src/editor_adapter.rs:142)). 이 항목은 복원 대상이 아니라 **재기준화 또는 `retired`** 판정 대상이다. — **판정 확정(S9A-3):** `재기준화 + 병합`. 반전된 계약(한글 합성 경사)을 이미 판정하는 `MV-RD-01` 에 `TS-6-3` 을 병합해 `legacy` 에 남겼다 — 별도 `retired` 레코드를 만들면 같은 판정이 두 레코드에 중복된다(원칙 1).

### 1.2 왜 "기준서 신설"만으로는 부족한가

결손을 그대로 둔 채 31항목 위에 기준서를 세우면, 판정 대상이 아닌 항목이 "판정 대상"으로 둔갑한다. **병합이 기준서보다 선행해야 한다.**

---

## 2. 설계 원칙

1. **항목은 한 번만 쓴다.** 항목 사실은 데이터 1곳, 판정 규칙은 산문 1곳. 같은 내용을 두 파일에 쓰지 않는다(원장 문서의 "내용 복사 금지" 원칙과 동일).
2. **ID 는 불변이다.** 재편성으로 번호가 이동하지 않는다. 폐기는 삭제가 아니라 `retired` 상태다.
3. **결손은 숨기지 않는다.** 커버되지 않는 출처는 `gaps` 에 명시해야만 존재할 수 있다. 명시되지 않은 결손은 검사 실패다.
4. **차단은 데이터로 표현한다.** "하네스가 없어 판정 불가"를 산문이 아니라 `measure` 필드로 적어, 기계가 셀 수 있게 한다.
5. **판정 결과는 대장에 쓰지 않는다.** 대장은 "무엇을 어떻게 판정하는가"만 담는다. 통과/실패 기록은 대시보드 로컬 저장이 소유한다(개인 작업 기록은 저장소 산출물이 아니다).

---

## 3. ID 체계

### 3.1 형식

```
MV-<DOMAIN>-<NN>         예: MV-ED-03
```

- `NN` 은 도메인별 2자리 일련번호. **재사용 금지**(폐기해도 번호를 다시 쓰지 않는다).
- 정규식: `^MV-(ED|RD|SC|IO|EX|SF|PF|MS)-\d{2}$`
- **번호 예약 (append 전용):** 이관이 도메인별 번호를 단조 증가시키므로, 후속 카드는 각 도메인의 **다음 빈 번호부터 append** 만 한다. `S9A-4`(WS7 표면·측정 항목 등재) 종료 시점의 예약 시작점은 `ED-44` · `RD-09` · `SC-09` · `IO-07` · `EX-05` · `SF-09` · `PF-06` · `MS-04` 이다. 이력: `S9A-3` 종료 시점 `ED-37`·`RD-09`·`SC-07`·`IO-07`·`EX-05`·`SF-07`·`PF-06`·`MS-01` ← v1 이관 종료 시점 `ED-06`·`RD-07`·`SC-04`·`IO-06`·`EX-05`·`SF-06`·`PF-04`·`MS-01`.

### 3.2 도메인 (판정 대상의 귀속 — 스프린트 아님)

| 코드 | 도메인 | 범위 |
|:--:|---|---|
| `ED` | 편집 동작 | Undo/Redo · 분할·병합 · 찾기·치환 · 선택 서식 · IME · 표 편집 |
| `RD` | 렌더·타이포 | 블록 렌더 · 들여쓰기 · 장식선 · 이탤릭 · 코드 블록 · 표 표시 |
| `SC` | 스크롤·레이아웃 | 가상화 · 레이아웃 불변 · 본문 최대 폭 · 접기 · 이동 응답성 |
| `IO` | 파일·세션 | 열기·저장 경로 · Save As 유도 · 자동 저장·복구 · 최근 문서 · 시작 문서 |
| `EX` | 내보내기 | PDF · HTML · Markdown |
| `SF` | 표면·접근성 | 로케일 · 패널 · 메뉴 · 포커스 링 · 키보드 경로 |
| `PF` | 성능 | 타이핑·이동·대용량 체감과 임계 |
| `MS` | 측정 자산 | 레이아웃 델타 · preferred-height · Golden Image |

**규칙:** 도메인은 **항목마다** 판정하며, 출처 스위트 경계와 일치할 필요가 없다. 예를 들어 `TS-3` 은 `SC`(이동 정합)와 `PF`(이동 응답성)로 갈린다. 출처 추적은 `source` 필드가 담당하므로 ID 에 스프린트를 인코딩하지 않는다.

### 3.3 구 ID 와의 관계

`TS-n-m` 과 `Vn-m` 은 **`legacy` 필드로만 보존**한다. 이관 규칙 3가지:

| 경우 | 처리 | 예 |
|---|---|---|
| 1출처 ↔ 1항목 | 그대로 이관, `legacy` 에 구 ID 1개 | `V1-1` → `MV-ED-01` |
| 두 출처가 같은 판정 | **1레코드로 병합**, `legacy` 에 2개 | `TS-6-1` + `V2-1` → `MV-RD-01` |
| 출처는 있고 대장에 없음 | **신규 레코드**, `legacy` 에 구 ID | `TS-1-1` → `MV-ED-10` |
| 대장에 있고 출처 없음 | 신규 레코드, `legacy` 에 대시보드 ID | `WS7-22` 서식 진입점 → `MV-ED-2x` |

`legacy` 값은 **전역 유일**해야 한다 — 같은 구 ID 가 두 레코드에 매핑되면 어느 쪽 판정이 이력인지 알 수 없다.

### 3.4 개명 파급 — 커밋된 코드가 구 ID 를 참조한다 (실측 16출현 / 15줄 / 6파일)

`V` 계열 ID 는 대시보드 안에만 사는 라벨이 아니다. 이미 커밋된 코드 주석과 테스트 문서주석에서 결함 식별자로 쓰이고 있다.

| 파일 | 참조 | 줄 / 출현 |
|---|---|:--:|
| [`pgml_editor/src/handlers/edit.rs`](../pgml_editor/src/handlers/edit.rs:138) | `V1-2` · `V1-3` · `V1-4` · `V1-5` · `V2-5` | 8줄 / 9 |
| [`pgml_editor/src/handlers/mod.rs`](../pgml_editor/src/handlers/mod.rs:645) | `V1-4` | 1줄 / 1 |
| [`pgml_editor/src/handlers/table.rs`](../pgml_editor/src/handlers/table.rs:195) | `V2-5` | 2줄 / 2 |
| [`pgml_editor/src/ui_renderer.rs`](../pgml_editor/src/ui_renderer.rs:149) | `V2-6` | 2줄 / 2 |
| [`pgml_editor/src/editor_adapter.rs`](../pgml_editor/src/editor_adapter.rs:142) | `V2-1` | 1줄 / 1 |
| [`pgml_editor/tests/slint_smoke_test.rs`](../pgml_editor/tests/slint_smoke_test.rs:362) | `V2-1` | 1줄 / 1 |
| **합계** | | **15줄 / 16** |

> **정정 기록 (실측):** 초안은 13곳으로 적었으나 실측은 **16출현 / 15줄 / 6파일**이다. `edit.rs` 8줄(초안 7) · `table.rs` 2줄(초안 1) 과소 계상이 원인이고, `edit.rs:412` 한 줄에 `V1-2`·`V1-4` 두 ID 가 함께 있어 출현 수가 줄 수보다 1 많다. 파일 수 6은 초안과 일치한다.

`legacy` 맵으로 해석은 가능하지만, 코드에 남은 구 ID 는 추적할 때 "대장에 존재하지 않는 ID" 로 보인다. **이관 작업에 15줄 16출현 갱신을 포함한다.**

### 3.5 라벨 충돌 — 수동 검증 그룹 `G*` 와 `ADR-004` 문법 규칙 `G*`

`G1`~`G7` 은 대시보드 **그룹** 라벨이면서 동시에 `ADR-004` 의 **문법 규칙** 번호다. 코드 주석은 두 의미를 같은 표기로 쓴다.

| 의미 | 실측 | 위치 |
|---|:--:|---|
| 수동 검증 **그룹** 라벨 | 9줄 | [`edit.rs`](../pgml_editor/src/handlers/edit.rs:95) 4 · [`handlers/mod.rs`](../pgml_editor/src/handlers/mod.rs:264) 4 · [`table.rs`](../pgml_editor/src/handlers/table.rs:195) 1 |
| `ADR-004` 접두 **없는** 문법 인용 | 7줄 | [`handlers/mod.rs`](../pgml_editor/src/handlers/mod.rs:673) · [`block_ops.rs`](../pgml_editor/src/block_ops.rs:173) · [`handlers/table.rs`](../pgml_editor/src/handlers/table.rs:269) · [`handlers/format.rs`](../pgml_editor/src/handlers/format.rs:121) · [`table_editor.rs`](../pgml_editor/src/table_editor.rs:23)·[`:48`](../pgml_editor/src/table_editor.rs:48)·[`:242`](../pgml_editor/src/table_editor.rs:242) |

**규칙:** v2 에는 그룹이 존재하지 않으므로 그룹 라벨은 ① 해당 항목 `MV-ID` 로 대체하거나 ② 항목이 특정되지 않으면 삭제한다. 문법 인용은 `ADR-004 G1` 처럼 접두를 명시해 충돌을 없앤다. 그룹 라벨을 그대로 두면 구 `V` ID 와 같은 결함(대장에 없는 라벨을 코드가 참조)을 재생산한다.

---

## 4. 레코드 스키마

### 4.1 필드 정의

| 필드 | 형식 | 필수 | 의미 |
|---|---|:--:|---|
| `id` | `MV-DOMAIN-NN` | ✔ | 정본 식별자, 불변 |
| `domain` | 도메인 코드 | ✔ | 3.2 표의 값 |
| `title` | 문자열 | ✔ | 한 줄 판정 대상 |
| `source` | 문자열 배열 | ✔ | 출처 ID — `TS-1-4` · `WS7-22` · `plan_suggested §10-21` |
| `ledger_ref` | 문자열 | | 원장 행 ID (`WS7-21` 등). 상태 전이의 연결점 |
| `legacy` | 문자열 배열 | | 구 ID (`V1-1` · `TS-1-4`). 이력 이행용 |
| `risk` | `verify` / `defect` | ✔ | `defect` = 현재 코드에 결함이 있을 것으로 의심 |
| `measure` | `manual` / `harness` / `auto` | ✔ | 판정 수단. `harness` 는 하네스 없이는 판정 불가 |
| `env` | 객체 | ✔ | `profile`(debug/release) · `viewport` · `dpi` · `locale` · `fonts` |
| `steps` | 문자열 배열 | ✔ | 절차 |
| `expect` | 문자열 | ✔ | 기대 결과 |
| `fail_if` | 문자열 | ✔ | **실패 판정** — `TS` 4열 표의 자산을 그대로 승계한다 |
| `threshold` | 객체 | | `value` · `unit` · `tolerance` 3요소. 수치 임계가 있을 때만 |
| `evidence` | 문자열 배열 | ✔ | 요구 증거 — 스크린샷 파일명 · 측정 로그 경로 · 재현 명령 |
| `status` | `active` / `retired` | ✔ | 폐기는 삭제가 아니다 |
| `note` | 문자열 | | 이관·정정 사유 (예: "`TS-1-7` 기대 결과를 현행 계약 `[B][/B]` 로 정정") |

### 4.2 값 규칙

- **`expect` 와 `fail_if` 는 둘 다 필수다.** 대시보드 v1 은 `expect` 만 있어 "기대와 다르면 실패"라는 판단을 사람이 매번 재구성해야 했다. `TS` 표는 이미 `실패 판정` 열을 갖고 있었고, 통합에서 이것을 **버리지 않는다**.
- **`threshold` 는 3요소를 모두 갖는다.** `value` 만 있고 `tolerance` 가 없으면 "0~1px" 같은 허용 오차를 표현할 수 없다.
- **`measure: "harness"` 항목은 착수 차단을 뜻한다.** 현재 `WS7-21`·`WS7-25`·`WS7-26` 이 여기 해당하며, `D-S8-5=A`(GUI 하네스 미도입) 유지 중에는 판정 불가다. Track B 가 승인되면 이 필드가 `auto` 로 바뀐다.

### 4.3 파일 골격 (mockup)

```json
{
  "schema_version": 2,
  "store_key": "pgml.manual-verify.v2",
  "domains": [
    { "code": "ED", "label": "편집 동작" },
    { "code": "RD", "label": "렌더·타이포" }
  ],
  "items": [
    {
      "id": "MV-ED-01",
      "domain": "ED",
      "title": "선택 구간만 서식 적용 (Bold)",
      "source": ["WS4-b"],
      "ledger_ref": "WS4-b",
      "legacy": ["V1-1"],
      "risk": "verify",
      "measure": "manual",
      "env": { "profile": "release", "viewport": "1280x800", "dpi": "100", "locale": "ko", "fonts": "system" },
      "steps": ["본문에 hello world 입력", "world 만 드래그 선택", "툴바 Bold 클릭"],
      "expect": "hello [B]world[/B] 가 된다",
      "fail_if": "줄 시작까지 감싸면 실패",
      "evidence": ["screenshot/MV-ED-01.png"],
      "status": "active",
      "note": "대시보드 V1-1 이관"
    }
  ],
  "gaps": [
    { "source": "TS-1", "missing": 13, "reason": "대시보드 재편성 시 탈락", "plan": "Sprint 9 Track A 복원" }
  ]
}
```

---

## 5. SSOT 배치 — 무엇이 어느 파일에 사는가

| 파일 | 책임 | 쓰면 안 되는 것 |
|---|---|---|
| `plans/manual_verification_ledger.json` | **항목 사실 정본** (레코드 배열 + `gaps`) | 판정 규칙 산문 |
| `plans/manual_verification_ledger.schema.json` | 형식 계약 (JSON Schema) | 필드 의미 서술 |
| `plans/manual_verification_criteria.md` | **판정 규칙 정본** — 어휘 · 환경 · 증거 요건 · 승격 절차 | 항목 목록 복제 |
| `plans/manual_verification_dashboard.template.html` | **표현 정본** — 셸·CSS·JS 골격 + 데이터 주입 지점 1개 (`S9A-5` 신설) | **항목 데이터** — 항목 사실은 대장에만 산다(테스트가 강제) |
| `plans/manual_verification_dashboard.html` | 판정 도구 (로컬 저장 · 요약) + **기준서 참조 패널**(생성 시점 주입 · 카드별 문맥 링크) | **항목 데이터를 손으로 쓰지 않는다** (생성물) · 기준서 문구를 직접 담지 않는다(주입만) |
| `plans/manual_verification_result.md` | **완료 선언 스냅샷** — 집계 · 항목별 판정 · 증거 목록 (`S9A-8` 신설) | 판정 과정 로그 · 항목 기대 결과 복제 (사실은 대장이 정본) |
| [`plans/project_backlog.md`](project_backlog.md) `S4-8` 행 | 상태 추적 | 항목 수치 하드코딩 (집계를 인용한다) |

> **Why 생성물로 두는가:** 대시보드가 31항목을 손으로 유지하다가 47항목 중 40항목이 대장에 없는 상태를 만들었다. 손 유지 방식은 이미 한 번 실패했으므로, 실패한 방식의 반복을 구조로 막는다.

> **이행 기록(`S10-3`):** 위 표의 `plans/manual_verification_criteria.md` 가 저장소에 없던 상태를 해소했다 — [`plans/manual_verification_criteria.md`](manual_verification_criteria.md) 신설(어휘 · 환경 · 증거 요건 · 승격·이관 절차). 현재 항목 수·예약 번호 실측은 그 문서 §4.6 이 정본이다(설계 §6.3 표의 85 는 `S9A-3`·`S9A-4` 완료 시점 이력).

---

## 6. 커버리지 매트릭스 설계

### 6.1 정방향 — 항목 → 출처

레코드의 `source` 로부터 자동 집계한다(손으로 쓰지 않는다).

### 6.2 역방향 — 출처 → 항목 (이 표가 결손을 드러낸다)

상태 4값:

| 상태 | 뜻 | 요건 |
|:--:|---|---|
| `covered` | 출처의 모든 항목이 레코드 ≥1 에 매핑 | 자동 판정 |
| `partial` | 일부만 매핑 | 누락분이 `gaps` 에 있어야 함 |
| `missing` | 0 매핑 | `gaps` 에 있어야 함 |
| `retired` | 폐기 결정 | 사유 필수 |

**핵심 규칙:** 매핑되지 않은 출처 항목은 **`gaps` 에 명시되어야만 존재할 수 있다.** 명시되지 않은 결손은 검사 실패다. `gaps` 가 비면 그때 `S4-8` 완료 선언이 성립한다.

### 6.3 초안 — 스위트 수준 (실측 기준)

```mermaid
flowchart LR
    subgraph 소스
        TS1[TS-1 Undo Redo 13]
        TS2[TS-2 디바운싱 4]
        TS3[TS-3 네비게이션 5]
        TS4[TS-4 찾기 8]
        TS5[TS-5 치환 7]
        TS6[TS-6 이탤릭 4]
        TS7[TS-7 회귀 6]
        V[대시보드 31항목]
        WS[WS7-22 와 23 신규 표면]
    end
    subgraph 도메인
        ED[ED 편집 동작]
        RD[RD 렌더 타이포]
        SC[SC 스크롤 레이아웃]
        IO[IO 파일 세션]
        EX[EX 내보내기]
        SF[SF 표면 접근성]
        PF[PF 성능]
        MS[MS 측정 자산]
    end
    TS1 -->|결손 13 복원| ED
    TS2 -->|결손 3 복원| ED
    TS2 -->|V7-3 병합| PF
    TS3 -->|결손 5 복원| SC
    TS4 -->|결손 8 복원| ED
    TS5 -->|결손 7 복원| ED
    TS6 -->|V2-1 병합| RD
    TS7 -->|부분 병합| IO
    TS7 -->|부분 병합| EX
    V --> RD
    V --> SC
    V --> IO
    V --> EX
    V --> SF
    V --> PF
    WS --> ED
    WS --> SF
    WS7M[WS7-21 25 26] -->|measure harness| MS
```

| 도메인 | 실측 항목 수 | 출처(실측) | 비고 |
|---|:--:|---|---|
| `ED` | **43** | `TS-1`(13) · `TS-2-2`~`4`(3) · `TS-4`(8) · `TS-5`(7) · `V1-1`~`V1-5`(5) · `WS7-22`(7) | 규모 최대 — Undo/Redo·찾기·치환 전량 복원 + 서식 진입점 7종 |
| `RD` | **8** | `TS-6-1`~`6-3` ↔ `V2-1` 병합 · `TS-6-4` · `V2-2`~`V2-6`(5) · `TS-7-5` | `V1-4` 는 `retired` 후 `risk` 재판정 |
| `SC` | **8** | `TS-3-3`~`3-5`(3) · `V3-1`~`V3-3`(3) · `WS7-23`(2) | 이동 응답성(`TS-3-1`·`3-2`)은 `PF` 로 분리 |
| `IO` | **6** | `V4-1`~`V4-5`(5) · `TS-7-6` | 시작 문서 로드는 `TS-7-6` 이 유일 |
| `EX` | **4** | `V5-1`~`V5-4`(4) · `TS-7-3` 병합 | |
| `SF` | **8** | `V6-1`~`V6-5`(5) · `TS-7-4` · `WS7-23`(2) | 포커스 링은 `V6-5`(`MV-SF-05`, `WS7-24` 추가) 승계 |
| `PF` | **5** | `TS-2-1` ↔ `V7-3` · `V7-1`·`V7-2`(2) · `TS-3-1`·`TS-3-2`(2) | |
| `MS` | **3** | `WS7-21` · `WS7-25` · `WS7-26` | 전부 `measure: harness` |
| **합계** | **85** | | |

> **실측 기록(S9A-3·S9A-4 완료 시점):** 위 항목 수는 초안 추정이 아니라 대장 `items` 집계 실측이다(합계 **85** · `gaps` **0**). 항목 수준 매핑은 `S9A-3`(TS 47항목)·`S9A-4`(WS7 표면·측정)에서 완료했고, 남은 것은 `S9A-5`(대시보드 v2 생성) 이후의 드리프트 검사다. 위 mermaid 의 출처 노드 수치는 **스위트 크기**(TS 47 = 13+4+5+8+7+4+6)이므로 실측 후에도 유효하다.

---

## 7. 드리프트 강제 수단

기계 검사 5종. 이 프로젝트가 이미 쓰는 강제 방식([`i18n_sweep_test.rs`](../pgml_editor/tests/i18n_sweep_test.rs) · [`layout_contract_test.rs`](../pgml_editor/tests/layout_contract_test.rs))을 그대로 적용한다.

| # | 검사 | 실패 조건 |
|:--:|---|---|
| 1 | 스키마 적합성 | 필수 필드 누락 · ID 정규식 위반 · `id` 중복 |
| 2 | `legacy` 전역 유일 | 같은 구 ID 가 두 레코드에 매핑됨 |
| 3 | 역방향 커버리지 | `gaps` 에 없는 출처 항목이 미매핑 |
| 4 | 대시보드 == 대장 | 재생성 결과와 커밋본 HTML 이 다름 — 구현: [`manual_verification_dashboard_test.rs`](../pgml_editor/tests/manual_verification_dashboard_test.rs) 의 `dashboard_is_regenerated_from_ledger`(비-ignore · 기본 게이트에서 실행). 대장은 `include_str!` 로 컴파일 시점에, 대시보드는 `fs::read` 로 런타임에 묶는다. **기준서(`criteria.md`)도 같은 경로로 묶는다** — 기준서를 고치면 재생성 없이는 검사 4 가 실패한다 |
| 5 | 어휘 고정 | `risk`·`measure`·`status` 에 정의 외 값 |

> **구현 완료(`S9A-6`):** 검사 1·2·3·5 는 [`manual_verification_ledger_test.rs`](../pgml_editor/tests/manual_verification_ledger_test.rs) 로 고정했다(비-ignore · 기본 게이트에서 실행). 검사 1 은 스키마 파일을 읽어 검증하는 미니 검증기를 돌린다 — 필수 필드·어휘·패턴을 Rust 에 다시 적지 않는다(§5 SSOT). 검사 5 의 어휘는 [`manual_verification_criteria.md`](manual_verification_criteria.md) §1 표에서 읽는다. 검증기·패턴 매처·기준서 파서에는 **주입 위반을 잡는지** 확인하는 민감도 테스트를 함께 두었다(항상 통과하는 검사기는 검사가 아니다).

```mermaid
flowchart TD
    A[ledger.json 정본] --> B[검사 1 스키마]
    A --> C[검사 2 legacy 유일]
    A --> D[검사 3 gaps 정합]
    A --> E[생성기]
    E --> F[dashboard.html 생성물]
    F --> G[검사 4 재생성 비교]
    H[criteria.md 판정 규칙] --> I[검사 5 어휘]
    F --> I
    D --> J[gaps 0 이면 S4-8 완료 가능]
```

---

## 8. 이행 절차 (v1 → v2)

1. `ledger.json` 골격 + 스키마 작성, `gaps` 에 **40항목 결손**을 실측 기록한다. — **완료:** [`manual_verification_ledger.json`](manual_verification_ledger.json) `gaps` 7건 합계 40, [`manual_verification_ledger.schema.json`](manual_verification_ledger.schema.json) 로 검증 통과(`jsonschema.validate` PASS)
2. 기존 31항목을 `MV-ID` 로 이관하고 `legacy` 에 구 ID 를 남긴다. `V1-4` 는 `retired` 처리하고 사유를 `note` 에 적는다. — **완료:** `items` 31건(`MV-ED-01`~`MV-PF-03`) · `legacy` 31개 전역 유일 · `MV-ED-04`(`V1-4`) `retired` · `MV-SF-05` `risk` `defect`→`verify` 재판정 · 검사 1·2·5 PASS
3. `TS` 47항목 중 미매핑분을 복원한다. **`TS-1-7` 처럼 현행 계약과 어긋난 기대 결과는 정정 후 복원**한다(정정 사실을 `note` 에 남긴다). — **완료:** `items` 31 → **71건**(신규 40건 · `legacy` 78개 전역 유일 · `gaps` 40 → **0**). 신규 배분은 `ED` 31(`MV-ED-06`~`36`) · `SC` 3 · `PF` 2 · `RD` 2 · `SF` 1 · `IO` 1 이고, 부분 대응 7항목(`TS-2-1`↔`MV-PF-03` · `TS-6-1`/`6-2`/`6-3`↔`MV-RD-01` · `TS-7-1`↔`MV-IO-01` · `TS-7-2`↔`MV-IO-02` · `TS-7-3`↔`MV-EX-01`·`MV-EX-04`)은 기존 레코드의 `source`·`legacy` 확장으로 병합했다. 검사 1·2·3·5 PASS · TS-1-1~TS-7-6 47항목 매핑 누락 0.
   - **정정 3건:** ① `TS-1-7` 기대 결과 `[B][/TC]` → `[B][/B]`([`handlers/edit.rs`](../pgml_editor/src/handlers/edit.rs:711)) ② `TS-7-4` 2모드 → **3모드**(`Wysiwyg`·`Hybrid`·`Text`, [`config.rs`](../pgml_editor/src/config.rs:17)) ③ `TS-7-5`(목록·인용·수평선)는 기존 레코드가 목록·코드블록만 커버해 **신규 `MV-RD-08`** 로 복원(인용·수평선 판정 공백 해소).
   - **결함 등재 2건(`risk: defect`):** `MV-ED-14`(구 `TS-1-9`) — 표 행·열 추가 경로가 `push_history` 를 호출하지 않아 Undo 대상이 아니다([`handlers/table.rs`](../pgml_editor/src/handlers/table.rs:151)). `MV-ED-15`(구 `TS-1-10`) — 행 삭제 UI 진입점이 없고 `delete-requested` 는 표 전체 삭제다([`handlers/table.rs`](../pgml_editor/src/handlers/table.rs:263) · 모델 [`delete_row`](../pgml_editor/src/table_editor.rs:220) 미배선). 후속 결함 카드로 승계한다.
   - **범위 밖 관찰 1건:** 검색·치환 토스트 문구가 i18n 키가 아니라 하드코딩이다([`handlers/mod.rs`](../pgml_editor/src/handlers/mod.rs:804)) — `locale=en` 에서 한국어가 잔존한다.
   - **실측 정정:** 계획 단계의 "신규 39건 · 총 70건" 은 오산이다 — `TS-6-3` 병합(−1)과 `TS-7-5` 신규 레코드(+1)가 상쇄되어 **신규 40건 · 총 71건**이 실측값이다.
4. `WS7-22`/`WS7-23`/`WS7-24` 신규 표면과 `WS7-21`/`WS7-25`/`WS7-26` 측정 항목을 추가한다. — **완료:** `items` 71 → **85건**(신규 **14건** · `legacy` 78개 유지·전역 유일 · `gaps` 0 유지). 배분은 `ED` 7(`MV-ED-37`~`43`, `WS7-22` 서식 진입점) · `SC` 2(`MV-SC-07`·`08`, 본문 최대 폭·서식 묶음 접기) · `SF` 2(`MV-SF-07`·`08`, `Ctrl+B`·상태바 `X9`) · `MS` 3(`MV-MS-01`~`03`, `measure: harness`).
   - **`WS7-24` 는 신규 0건:** 포커스 링은 `MV-SF-05`(구 `V6-5`)가 이미 판정하며 `WS7-24` 커밋 `595875d` 로 결함 전제가 소멸했다. 대신 `MV-SF-05` 의 `source` 에 `WS7-24` 를 추가해 원장 행과 대장 레코드를 연결했다(`legacy` 불변).
   - **`legacy` 생략 규칙:** `WS7-*` 신규 표면은 구 검증 ID 가 없어 매핑 대상이 없다 → `legacy` 를 쓰지 않고 `source`·`ledger_ref` 로만 추적한다. `S9A-3` 에서 만든 "신규 레코드는 `legacy` 에 구 ID" 규칙(§3.3)의 적용 대상이 아니다.
   - **결정:** `MV-MS-03`(`WS7-26` Golden Image 3해상도)은 레코드 3분할 대신 **1레코드 + `steps` 열거**로 두고 `env.viewport` 에 3해상도를 병기했다 — 판정 단위가 "기준 생성" 1건이고 번호 예약을 아낀다. `threshold` 는 `MV-MS-01` 에만 부여(1px · tolerance 0).
   - **차단 비용 실측:** `measure: harness` 가 **3건**이 됐다(`D-S8-5` GUI 하네스 미도입 유지 중 판정 불가). 설계 §10 의 "측정 트랙 차단이 데이터로 드러난다"가 이 수치로 성립한다.
   - 검사 1·2·3·5 PASS(`jsonschema` 4.26.0 · `id` 중복 0 · `legacy` 중복 0 · TS 47항목 매핑 누락 0 · 어휘 `measure` {manual 82, harness 3}).
5. 생성기로 대시보드 v2 를 만들고 검사 5종을 통과시킨다. — **완료(생성기 + 검사 4):** [`manual_verification_dashboard_test.rs`](../pgml_editor/tests/manual_verification_dashboard_test.rs) 신설 — `render_dashboard()` 순수 함수 · `#[ignore]` 생성기 · **검사 4**(비-ignore `dashboard_is_regenerated_from_ledger`) · 템플릿 무결성 가드(`template_carries_no_item_facts`). 템플릿을 [`manual_verification_dashboard.template.html`](manual_verification_dashboard.template.html) 로 분리(§5 표 갱신), 데이터는 `<script type="application/json">` 블록 주입(`<` → `\u003c` 이스케이프로 블록 조기 종료 차단), 대장은 `include_str!`·대시보드는 런타임 `fs::read`. 생성물 **31항목 → 85항목**(96KB → 119KB · pretty JSON 으로 항목 단위 diff). 검사 5종 중 나머지 4종은 `S9A-6` 소관이다. — **완료(`S9A-6`):** 신설 [`manual_verification_ledger_test.rs`](../pgml_editor/tests/manual_verification_ledger_test.rs)(테스트 7건) — 검사 1(스키마 적합성 + `id` 중복 · 스키마 파일을 읽는 미니 검증기) · 검사 2(`legacy` 전역 유일) · 검사 3(역방향 커버리지 — TS 47 + 대시보드 v1 31 = 78개 출처 항목, 미매핑 0 · `gaps` 정합) · 검사 5(어휘 고정 — 기준서 §1 표를 읽는다) + 민감도 테스트 3건(주입 위반 7종 검출 · 패턴 매처 거부 능력 · 기준서 파서). 게이트: `cargo test --workspace` **451 passed / 0 failed / 3 ignored**(기준선 444 → **+7**) · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0**. **커밋 경계(2커밋):** 코드 **`f84eca6`**([`manual_verification_ledger_test.rs`](../pgml_editor/tests/manual_verification_ledger_test.rs) 신규 1파일) → 문서 **`aecaf32`**(설계 §7·§8 + 기준서 §4.5). 각각 독립 revert 가능 — 문서 커밋만 되돌려도 테스트는 통과하고, 코드 커밋만 되돌리면 문서가 가리키는 테스트 파일이 사라진다.
   - **런타임 확인(생성물 검증):** DOM 스텁으로 실제 JS 를 실행해 `85항목 · 8섹션 · expect/fail_if 각 85 · 판정 불가 3 · 폐기 1 · 판정 가능 81 × 라디오 3 = 243` 확인. v1 판정 이행도 확인(`V1-1`→`MV-ED-01` · `V3-3`→`MV-SC-03` · 미매핑 구 ID 폐기 · **v1 키 보존**).
   - **게이트:** `cargo build/test/clippy --workspace --all-targets` **428 passed / 0 failed / 2 ignored**(기준선 426 → +2) · clippy `-D warnings` 경고 0.
6. 기준서(`criteria.md`)를 작성한다 — 어휘·환경·증거·승격 절차.
7. 판정 이력 이행 — 대시보드 `store_key` 를 `pgml.manual-verify.v1` → `v2` 로 올리고, 로드 시 `legacy` 맵으로 구 판정을 새 ID 로 옮긴다. 구 키는 지우지 않는다(되돌리기 보존). — **완료(대시보드 측 이행 로직):** 저장 키를 **하드코딩하지 않고** 대장의 `store_key` 에서 읽는다(v1 은 HTML 377행에 리터럴이었다). 로드 시 v2 키가 비어 있고 v1 키에 판정이 있으면 `LEGACY_MAP`(대장 `legacy` 78개 · 전역 유일)으로 `MV-ID` 에 이행한다 — 매핑이 없는 구 ID 는 버린다. **v1 키는 삭제하지 않는다**(되돌리기 보존 · `D5=A`).
8. 코드 주석의 구 ID 참조를 `MV-ID` 로 갱신한다(§3.4). — **완료:** 9파일 / 구 ID 16출현 → `MV-ID`, 그룹 라벨 9줄 제거, `ADR-004` 접두 7줄 명시. 잔존 구 ID 0
9. **완료 선언 스냅샷** — 모든 항목의 판정이 끝나면 집계·항목별 판정·증거 목록을 `plans/manual_verification_result.md` 로 커밋한다. 판정 과정 자체는 localStorage 가 소유하지만(원칙 5), **완료 선언의 근거는 저장소에 남아야 제3자가 재현할 수 있다.** — **골격 완료(`S9A-8`):** [`plans/manual_verification_result.md`](manual_verification_result.md) 신설 — §0 지위(판정 과정 ≠ 저장소 산출물, 결과만 스냅샷) · §1 스냅샷 메타 · §2 도메인별 집계(판정 불가를 통과로 세지 않는다) · §3 판정 불가·제외 목록 · §4 `risk: defect` 판정 결과 · §5 항목별 판정 표 · §6 실패 항목 후속 · §7 완료 체크리스트. 수치는 손으로 세지 않고 집계를 인용한다(원장 운영 규칙 3). **현재 스냅샷 미확정** — 표는 비어 있고 빈 칸은 "판정 없음" 이다(통과로 읽지 않는다). **커밋 경계:** `00c09fc`(문서 3파일 — 신설 1 + 설계 §5·§8 + 기준서 §0 · 코드 변경 0).

---

## 9. 미결정 사항

| ID | 결정 | 선택지 | 권고 | 근거 |
|:--:|---|---|:--:|---|
| `D1` | 항목 데이터 정본 형식 | (A) JSON + JSON Schema / (B) Markdown 표만 | **(A)** | 항목 78건 이상을 표로 유지하면 사람 손 편집 오류가 누적된다. 형식 계약이 있어야 검사 5종이 성립한다 |
| `D2` | 대시보드 동기화 | (A) 생성 + 재생성 비교 / (B) 수기 임베드 + ID 계약만 | **(A)** | 손 유지 방식이 이미 40항목 탈락을 냈다. 단 생성기는 **새 바이너리를 만들지 않고** [`perf_baseline_test.rs`](../pgml_editor/tests/perf_baseline_test.rs) 처럼 `#[ignore]` 하네스로 둔다 — 툴체인 균일, 새 빌드 산출물 0 |
| `D3` | ID 체계 | (A) `MV-DOMAIN-NN` 신설 / (B) `Vn-m` 유지 | **(A)** | `V` 의 `n` 은 그룹 서수라 재편성 때 번호가 이동한다. 실제로 그 재편성에서 TS 스위트가 탈락했다 |
| `D4` | 결손 40항목 처리 | (A) 전량 계약 정합 후 복원 / (B) 필요한 것만 복원 + 나머지 `retired` | **(A)** | `TS` 스위트는 Sprint 4 종료 조건으로 승인된 판정 단위다. 사후 `retired` 는 완료 기준을 축소하는 행위다. 계약이 반전된 항목(`TS-6-3`)은 예외로 `retired` 또는 재기준화 대상이다 |
| `D5` | 판정 이력 저장 | (A) localStorage 유지 + v2 키 이행 / (B) 저장소 내 JSON | **(A)** | 판정은 개인 작업 기록이지 저장소 산출물이 아니다(워크스페이스 격리 규칙) |
| `D6` | 결손 목록 위치 | (A) `ledger.json` 내 `gaps` / (B) 별도 파일 | **(A)** | 단일 파일 SSOT. 별도 파일은 두 정본을 다시 만든다 |
| `D7` | 완료 선언의 근거 보존 | (A) 판정은 localStorage + 완료 시 스냅샷 커밋 / (B) 판정 자체를 저장소에 상시 저장 | **(A)** | 판정 과정은 개인 기록이지만(원칙 5) **완료 선언의 근거는 제3자가 재현 가능해야 한다.** 스냅샷 1파일이 그 최소 요건이다 |

---

## 10. 이 설계가 만드는 결과

- **`S4-8` 이 판정 가능 상태가 된다.** 지금은 기준이 없어 판정을 못 하는 것이 아니라, 대장이 결손되어 **판정 대상조차 확정되지 않았다.**
- **측정 트랙 차단이 데이터로 드러난다.** `measure: "harness"` 항목 수가 곧 `D-S8-5` 결정의 비용이다. Track B 승인 여부와 무관하게 이 수치가 원장에 남는다.
- **"승계했는데 승계처에 없다"가 재발하지 않는다.** 검사 3 이 `gaps` 명시 없는 누락을 막는다.
- **완료 선언이 재현 가능해진다.** 판정 과정은 로컬에 두되, 완료 시 스냅샷 1파일이 저장소에 남아 제3자가 근거를 확인할 수 있다(`D7`).

> **정직성 고지:** 항목 수치는 실측이다 — 대시보드 v1 31 · Sprint 4 시나리오 47 · 전면 미커버 40 · 부분 대응 7. 병합 후 총 항목 수는 아직 확정되지 않았고, 총계는 항목 수준 매핑이 끝난 뒤 실측으로만 기록한다.
