# 클리닝 계획 — 크레이트 분리 · Push 완료 후 뒷정리

> 작성: 아키텍트 모드
> 배경: 커밋 `d9c2ead`로 pgml/pgml_editor 크레이트 분리를 완료하고 원격 `main`에 push 성공.
> 현재 상태: 로컬 `main` = 원격 `PGML/main` = `d9c2ead` (완전 동기화), 워킹 트리 클린.
> 목적: 남은 잔여 브랜치·refs·산출물·문서를 의도에 맞게 정리하기 위한 후보 목록과 판단 근거 제공.

---

## A. Git 브랜치 / 원격 트래킹 정리

| # | 항목 | 상태 | 권장 조치 |
|---|------|------|-----------|
| A1 | 로컬 브랜치 `chore/pgml-crate-separation` | 잔존 (`d9c2ead`, `main`과 동일 커밋) | `git branch -d chore/pgml-crate-separation` 삭제 — 이미 main으로 통합되어 정보 손실 없음 |
| A2 | stale remote-tracking ref(`PGML/master` 등) | 원격엔 `main`만 존재 → 로컬에 낡은 ref 가능성 | `git remote prune PGML` 로 원격에 없는 ref 정리 |
| A3 | 원격 URL HTTPS → SSH 전환 반영 | 이미 로컬 `.git/config` 반영됨 | (선택) README/협업 문서에 SSH 인증 사용 안내 반영 여부 확인 |

**판단 근거**: A1은 병합 완료 브랜치라 삭제가 안전. A2는 원격 목록과 로컬 ref 간 불일치만 제거.

---

## B. 저장소 루트 산출물 / 무시 파일 정리

| # | 항목 | 상태 | 권장 조치 |
|---|------|------|-----------|
| B1 | `Documents/` (gitignore 대상) | [`pgml_editor/src/main.rs`](../pgml_editor/src/main.rs:20)가 `Documents/PGML_Specification.PGML`을 런타임 로드 | **삭제 금지** — 프로그램 의존 예제 문서. 유지 |
| B2 | `target/` | gitignore 대상 빌드 산출물 | 디스크 정리 필요시 `cargo clean`. 커밋 대상 아님 |
| B3 | `trouble_shooting`, `Untitled.pgml` | gitignore 대상 임시 파일 | 삭제 여부 사용자 판단 (히스토리 보존 목적이면 유지) |
| B4 | `test_scroll_app/` | 스크래치/예제 프로젝트. gitignore 미등록 | **확인 필요** — tracked·의도 파악 후 (a) 유지 (b) `git rm -r --cached` + `.gitignore` 등록 |
| B5 | `.serena/` | 이미 `.gitignore` 등록됨 | 추가 조치 불필요 (완료) |

**판단 근거**: B1은 실행 시점에 반드시 존재해야 함. B4는 현재 커밋 포함 여부를 실행 시점에 `git ls-files`로 재확인 후 결정.

---

## C. 문서 / 협업 상태 정리

| # | 항목 | 상태 | 권장 조치 |
|---|------|------|-----------|
| C1 | [`kanban.md`](../kanban.md:1) / [`kanban_hotfix.md`](../kanban_hotfix.md:1) | 이번 작업(크레이트 분리 완료·push) 반영 여부 미확인 | 프로젝트 작업 보드 관례에 맞춰 완료 항목 갱신 |
| C2 | [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md:1) 등 | 새 pgml/pgml_editor 2-크레이트 구조 반영 여부 미확인 | 분리 완료 후 구조 설명 동기화 필요 여부 확인 |
| C3 | [`plans/pgml_crate_separation.md`](../plans/pgml_crate_separation.md:1) 외 계획 문서 | 완료된 계획 다수 | 히스토리 보존 관례상 유지 권장 (삭제 금지) |

**판단 근거**: C1·C2는 '기록 갱신' 성격 — 범위 확정 후 문서/기록 전문 모드로 위임.

---

## D. IDE 상태 정리 (수동)

| # | 항목 | 상태 | 권장 조치 |
|---|------|------|-----------|
| D1 | 삭제된 구 경로 참조 VSCode 탭 | `src/parser/ui/*`, `src/handlers/file.rs` 등 (→ `pgml_editor/src/ui/*`, `pgml_editor/src/handlers/*`로 이동) | 사용자가 닫기 — 에이전트는 탭 제어 불가 |

---

## 실행 후 검증 체크리스트

1. `git branch -vv` → 로컬 브랜치가 `main` 단일(또는 의도된 것만)
2. `git remote -v` → SSH URL 유지 확인
3. `git status -sb` → 워킹 트리 클린 유지
4. (B4 수행 시) `git ls-files | grep test_scroll_app` 결과 반영 확인
5. (C1·C2 수행 시) 변경분 커밋·push 가능 여부 확인

---

## 권장 실행 방식

- **A(전체) + B(사용자 판단 항목)**: `git-workflow-manager` 모드에서 즉시 실행 가능
- **C(기록 갱신)**: 문서 갱신이므로 문서 전문 모드 또는 `git-workflow-manager`에서 kanban/docs 갱신 후 별도 커밋
- **D(탭 정리)**: 사용자 수동 조치
