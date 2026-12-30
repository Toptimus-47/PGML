# Sprint 11~14 — 배포 가능 패키징 파이프라인 계획

> **목표(최종):** 누구나 설치해서 `.pgml` 파일을 더블클릭으로 열고 편집·저장·PDF 내보내기까지 할 수 있는 **3 OS(Linux·Windows·macOS) 배포물**을, 로컬과 CI 가 **같은 스크립트**로 재현 가능하게 생산한다.
>
> **전략:** 리스크 우선 정렬 + 공통 선행 + 얇은 수직 슬라이스.
> ① 아직 한 번도 검증된 적 없는 "3 OS 빌드·테스트"를 **먼저** 관측으로 확정하고,
> ② 공통 전제(CLI·경로·시작 문서·재현성)를 한 번만 고쳐 3 OS 이득을 얻고,
> ③ 설치 도구가 필요 없는 **가장 단순한 산출물**로 배포 경로를 1회 관통한 뒤,
> ④ `.deb`·설치본·dmg 로 두껍게 만들고,
> ⑤ 인증서 의존(서명·공증)은 마지막에 붙인다.
>
> **원장:** 상태 추적은 [`plans/project_backlog.md`](project_backlog.md) 가 정본이다. 이 문서는 스프린트 경계·게이트·인계 조건만 담는다.
>
> **이미 완료(Sprint 11 착수 전 선행분, P0):** CLI 계약([`pgml_editor/src/cli.rs`](../pgml_editor/src/cli.rs)) · 시작 문서 정책([`pgml_editor/src/startup.rs`](../pgml_editor/src/startup.rs)) · OS 경로 계층([`pgml_editor/src/paths.rs`](../pgml_editor/src/paths.rs)) · 빌드 재현성([`rust-toolchain.toml`](../rust-toolchain.toml), [`.gitignore`](../.gitignore)) · 패키지 메타데이터([`Cargo.toml`](../Cargo.toml)) · fmt 정책([`rustfmt.toml`](../rustfmt.toml), [`.gitattributes`](../.gitattributes)) + 전수 정규화.
> 실측 기준선: `cargo test --workspace` **483 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` **경고 0** · `cargo fmt --all -- --check` **rc=0** · 릴리스 바이너리 **43 MiB**(미 strip, strip 예정).

---

## 스프린트 개요

| 스프린트 | 주제 | 핵심 질문 | 종료 판정 |
|---|---|---|---|
| **S11** | 크로스 플랫폼 CI 기준선 | "3 OS 에서 빌드·테스트가 통과하는가" | 3 OS CI 잡 green + 실패 지점 목록 0 |
| **S12** | 패키징 기반 + 얇은 산출물 | "설치 없이 실행되는 산출물이 3 OS 에서 나오는가" | OS 별 산출물 1종 생성 + `--version` 실행 확인 |
| **S13** | 설치본 + 파일 연결 | "설치 후 `.pgml` 더블클릭이 열리는가" | `.deb`·설치본·dmg 설치 → 파일 열기 확인 |
| **S14** | 릴리스 자동화 + 서명 + E2E | "태그 하나로 초안 릴리스가 나오는가" | `v*` 태그 → GitHub Release 초안 + E2E 통과 |

```mermaid
graph LR
  A[S11 CI 기준선<br/>3 OS green] --> B[S12 얇은 산출물<br/>tar.gz ZIP app]
  B --> C[S13 설치본<br/>deb 설치본 dmg]
  C --> D[S14 릴리스 자동화<br/>태그 draft 서명 E2E]
```

**의존 규칙:** 각 스프린트의 종료 조건이 다음 스프린트의 착수 전제다. 앞 스프린트가 미달이면 뒤 스프린트를 시작하지 않는다(추정으로 넘기지 않는다).

---

## Sprint 11 — 크로스 플랫폼 CI 기준선

> **목표:** "3 OS 에서 `build`·`test`·`clippy` 가 통과한다"를 **관측으로 확정**한다.
> 이 스프린트의 결과가 나쁘면(예: macOS 에서 skia 링크 실패) 뒤의 모든 패키징 투자가 무의미해지므로 가장 앞에 둔다.
>
> **범위 밖:** 산출물 생성, 설치본, 서명.

| ID | 항목 | 게이트 | 비고 |
|:--:|---|---|---|
| `S11-0` | **선행(사용자):** P0 기능 커밋 · fmt 정규화 커밋 · `.git-blame-ignore-revs` 등록 | `git log` 에 3커밋 존재 | fmt 게이트는 정규화 커밋 이후에만 의미가 있다 |
| `S11-1` | `.github/workflows/ci.yml` 신설 — matrix `ubuntu-latest`·`windows-latest`·`macos-latest` · checkout → 툴체인([`rust-toolchain.toml`](../rust-toolchain.toml) 사용) → `cargo build --workspace` → `cargo test --workspace` → `cargo clippy --workspace --all-targets -- -D warnings` | 3 잡 green | Skia 사전 빌드 산출물 캐시 경로는 **첫 실행 로그로 확정**(추정 금지) |
| `S11-2` | fmt 게이트 — `ubuntu` 잡 **단독**에 `cargo fmt --all -- --check` | green | 서식은 OS 무관 → 3중 실행은 낭비. CRLF 차단은 [`.gitattributes`](../.gitattributes) 가 담당 |
| `S11-3` | **실패 지점 목록화** — OS 별 실패 테스트·사유·재현 조건을 [`plans/sprint11_decision_record.md`](sprint11_decision_record.md) 표에 기록 | 목록 0 또는 이월 사유 기록 | 수치는 실행 로그만 기록(추정 금지) |
| `S11-4` | 테스트 정합성 수정 — 경로 구분자 하드코딩 · CWD 상대 전제(`.local_data`) · `temp_dir()` 사용처 | 3 OS test green | 원칙: **제품 코드가 아니라 테스트 전제를 고친다** |
| `S11-5` | Windows 견고성 — 릴리스 콘솔 억제(`windows_subsystem`) · [`fs_atomic.rs`](../pgml_editor/src/fs_atomic.rs) 교체 실패 재시도 | Windows 잡 green | `S11-3` 관측 결과에 따라 **필요분만** |
| `S11-6` | 원장·로드맵 등재 | 링크 위생 위반 0 | [`plans/project_backlog.md`](project_backlog.md) · [`plans/sprint_roadmap.md`](sprint_roadmap.md) |

**종료 조건:** 3 OS CI green · fmt 게이트 green · 실패 지점 목록 0(또는 이월 사유 명시) · 로컬 `cargo test --workspace` 483 pass 유지.
**인계:** "3 OS 에서 `cargo build --release` 가 통과한다"는 사실이 S12 의 전제가 된다.

---

## Sprint 12 — 패키징 기반 + 얇은 산출물

> **목표:** 각 OS 에서 **단일 스크립트**로 "설치 없이 실행되는 산출물"을 만들고, 그 산출물이 실제로 실행됨을 확인한다.
>
> **범위 밖:** 설치 프로그램, 파일 연결, 서명(ad-hoc 제외).

| ID | 항목 | 게이트 | 비고 |
|:--:|---|---|---|
| `S12-1` | **배포 ADR** — [`plans/sprint12_packaging_decision_record.md`](sprint12_packaging_decision_record.md): 제품 표시명 · deb 패키지명 · macOS 번들 ID(역DNS) · Windows 게시자명 · 버전·태그 정책 · 서명 방침 · 라이선스 동봉 위치 | 사용자 승인 결정 기록 | 식별자가 실제로 필요해지는 첫 시점이다 |
| `S12-2` | `packaging/` 신설 — 아이콘 **원본 1벌**(SVG+PNG 1024)에서 파생(hicolor 256/128/48, `.ico`, `.icns`) · [`LICENSE`](../LICENSE) · [`THIRD_PARTY_NOTICES`](../THIRD_PARTY_NOTICES) · `welcome.pgml` 배치 규칙 표 + Slint 창 아이콘 배선 | 자산 매핑 표 존재 · 앱 창 아이콘 표시 | 파생 자산은 커밋하거나 스크립트가 생성(둘 중 하나로 고정) |
| `S12-3` | **버전 파생 단일 지점** — 스크립트가 [`Cargo.toml`](../Cargo.toml) `[workspace.package].version` 을 읽어 파일명·메타데이터에 주입 | 스크립트에 버전 하드코딩 0 | 버전 문자열은 1곳에서만 나온다 |
| `S12-4` | `[profile.release]` 정리 — `strip` · `lto = "thin"` · `codegen-units = 1` 적용 후 **43 MiB 기준선 대비** 전후 크기·빌드 시간 표 | 재측정 표 기록 | 렌더러 feature 축소는 별건(품질 회귀 검증 비용) |
| `S12-5` | Linux 얇은 산출물 — 릴리스 `tar.gz`(바이너리 + LICENSE + THIRD_PARTY_NOTICES + README 발췌) | 산출물 생성 + `--version` 출력 | `dpkg-deb` 는 S13 |
| `S12-6` | Windows 얇은 산출물 — 포터블 `ZIP` | 산출물 생성 + `--version` 출력 | 설치본은 S13 |
| `S12-7` | macOS 얇은 산출물 — `.app` 번들(기본 `Info.plist`) + **ad-hoc 서명** | `.app` 실행 + `--version` 출력 | arm64 는 서명 없으면 실행 자체가 거부된다 |

**종료 조건:** 3 OS 각각 산출물 1종 생성 · 산출물 실행 확인(`--version`) · 크기·의존성 표 기록 · 산출물에 라이선스 동봉.
**인계:** 스크립트 구조(`packaging/` 진입점 1개)가 S13 설치본 생성의 기반이 된다.

---

## Sprint 13 — 설치본 + 파일 연결

> **목표:** 설치 → `.pgml` 더블클릭 → 앱이 그 문서로 열림. (CLI 계약은 P0 에서 이미 구현됨: [`cli.rs`](../pgml_editor/src/cli.rs))

| ID | 항목 | 게이트 | 비고 |
|:--:|---|---|---|
| `S13-1` | Linux `.deb` — `control` 템플릿(실측 동적 의존 13종 → 데비안 패키지명 매핑) · `.desktop`(`Exec=pgml_editor %F`, `MimeType=application/x-pgml`) · MIME xml · hicolor 아이콘 · `/usr/share/doc/pgml-editor/` 라이선스 2종 | `desktop-file-validate` 0 · `dpkg-deb -I/-c` · 신규 컨테이너 `apt install ./x.deb` 후 실행 | 우선순위 `fakeroot` 불필요 여부 확인 |
| `S13-2` | Windows 설치본 + `.pgml` 연결 — 방식 확정(NSIS/MSI/포터블+연결 스크립트) 후 구현 | 설치 → 더블클릭 열기 | 방식은 `S12-1` ADR 에서 결정 |
| `S13-3` | macOS `dmg` + `Info.plist` `CFBundleDocumentTypes`/`UTExportedTypeDeclarations`(UTI) 등록 | 설치 → 더블클릭 열기 | UTI 식별자는 `S12-1` ADR 정본 |

**종료 조건:** 3 OS 각각 설치 → 파일 연결 동작 확인 · 파일 연결로 넘어온 인자가 [`startup.rs`](../pgml_editor/src/startup.rs) `Opened` 경로로 처리됨을 확인.
**인계:** 설치·연결 산출물이 S14 릴리스 워크플로의 수집 대상이 된다.

---

## Sprint 14 — 릴리스 자동화 · 서명 · E2E

> **목표:** `v*` 태그 하나로 3 OS 산출물이 GitHub Release **초안**으로 올라온다.

| ID | 항목 | 게이트 | 비고 |
|:--:|---|---|---|
| `S14-1` | `.github/workflows/release.yml` — 태그 트리거 → 3 OS 빌드 → **S12/S13 스크립트 호출** → `upload-artifact` → `gh release create --draft` | 태그 1회로 초안 릴리스 생성 | CI 에 패키징 로직을 다시 구현하지 않는다(이중 구현 금지) |
| `S14-2` | 서명·공증 — 인증서 보유 시 Authenticode / Developer ID + notarization, 미보유 시 ad-hoc + **경고 문구 확정** | 방침 대로 적용 | 인증서는 다른 작업을 막지 않으므로 최후 |
| `S14-3` | 클린 환경 E2E — 컨테이너(`.deb`) / Windows 러너(ZIP·설치본) / macOS 러너(`.app`): 열기 · 편집 · 저장 · 재실행 · 복구 프롬프트 · PDF 내보내기 | E2E 항목 전건 통과 기록 | 기존 배포 전 기준선과 동일 항목 |
| `S14-4` | [`plans/release_checklist.md`](release_checklist.md) + [`README.md`](../README.md) 배포 절 | 문서 링크 위생 0 | 체크리스트가 릴리스 게이트의 정본 |
| `S14-5` | 첫 릴리스 `v0.1.0` — 태그 + 릴리스 노트(서명 미보유 시 실행 경고 포함) | 초안 리뷰 후 공개 | 공개는 사용자 판정 |

**종료 조건:** 태그 1회로 초안 릴리스 생성 · E2E 통과 · 체크리스트 문서 존재.
**인계:** 이후 패치 릴리스는 `S14-1` 워크플로 재실행만으로 끝난다.

---

## 이월·비스프린트 항목

| 항목 | 상태 | 처리 |
|---|:--:|---|
| `S10-6` 목록 화면 카드·미리보기 | `[Blocked]` | 소스 확보 후 별도 스프린트 |
| `S4-8` GUI 육안 검증(서식·중첩 렌더) | `[Carried]` | 수동 검증 대장(`plans/manual_verification_ledger.json`) 절차로 계속 |
| 첫 실행 로케일 감지(시스템 로케일 → `Locale`) | 후보 | S12 이후 여유 시 편입, 아니면 S15 후보로 원장 상주 |
| Slint 렌더러 feature 축소(바이너리 크기) | 후보 | 품질 회귀 검증 비용이 커서 S12-4 측정 결과를 본 뒤 판단 |

## 의사결정 대기 목록 (S12-1 ADR 에서 확정)

1. 제품 표시명 / deb 패키지명 / macOS 번들 ID(역DNS) / Windows 게시자명
2. Windows 설치본 방식(NSIS · MSI · 포터블 + 연결 스크립트)
3. 서명 인증서 보유 여부(Windows Authenticode · Apple Developer ID + notarization)
4. 버전·태그 정책(현재 `0.1.0` → `v0.1.0` 태그 규칙, 프리릴리스 표기)
5. 파생 아이콘 자산을 커밋할지 스크립트 생성할지

---

## 브랜치·PR 작업 규약 (Sprint 11~14 공통)

> **목적:** `main` 을 항상 "게이트를 통과한 상태"로 유지하고, 모든 변경에 **리뷰 지점과 되돌리기 경계**를 남긴다.
> **역할:** 커밋·푸시·브랜치·PR 생성은 code 모드가 수행한다. 사용자는 **PR 머지 판정**과 **민감정보(Secrets) 등록**만 담당한다.

### ① 원격 기준선 정렬 (착수 전 1회)

실측(2026-12-28): 로컬 `main` = `6beda86`, `origin/main` = `dbcf214` → **19 커밋 ahead**(전부 완료된 S9A·S10 작업분).

- **`git push origin main` 으로 그대로 올린다.** 강제 푸시·이력 재작성 금지.
- Why: ① 이력 재작성은 `CMT` 절이 보장하는 되돌리기 경계를 파괴한다. ② 브랜치를 만들어 19 커밋을 PR 에 끌고 들어가면 PR 이 "이미 완료된 스프린트" 로 비대해져 리뷰가 무의미해진다. ③ 이 19 커밋은 CI 워크플로가 존재하기 **전**의 완료분이므로 게이트 없이 올라가는 것이 정상이다(현재 원격에 워크플로 파일 자체가 없다).

### ② 브랜치 규약

| 항목 | 규약 |
|---|---|
| 생성 기준 | `main` (정렬 직후) |
| 이름 | `chore/s11-packaging-foundation` — `<type>/<스프린트>-<주제>` |
| 단위 | 스프린트 1개 = 브랜치 1개. 머지 후 삭제 |
| `main` 직접 푸시 | **금지**(PR 경유). 예외는 위 ① 기준선 정렬 1회뿐 |

### ③ 커밋 경계 (Sprint 11 착수분 4커밋)

| # | 커밋 메시지 | 포함 파일 | revert 성질 |
|:-:|---|---|---|
| 1 | `feat(release): 배포 파이프라인 P0 — CLI 계약·시작 문서 정책·OS 경로·빌드 재현성·메타데이터` | P0 내용 변경 `.rs` 6개 + `Cargo.toml` 3개 + `.gitignore` + `editor.slint` + `cli.rs` + `rust-toolchain.toml` | 기능만 사라짐 |
| 2 | `style: cargo fmt 전수 정규화 — 동작 변경 0` | `rustfmt.toml` + `.gitattributes` + 남은 `.rs` 52개 | 서식만 복원 |
| 3 | `chore: .git-blame-ignore-revs 등록` | 커밋 2의 해시 | blame 소음 차단 |
| 4 | `docs: Sprint 11~14 패키징 계획` | 이 문서 | 문서만 |

- **코드/문서 분리**(원장 `CMT` 절 규약). 각 커밋은 **독립 revert** 가 성립해야 한다.
- 커밋 3의 해시는 커밋 2 직후 `git rev-parse HEAD` 로 얻는다 — 브랜치 머지 후에도 커밋 해시는 불변이다.
- 중간 커밋에서 `cargo fmt --check` 는 커밋 2 이후에만 초록이다(커밋 1 시점에는 52파일 미정규화). 커밋마다 초록이 필요하면 1·2 를 합친다 — 이번 브랜치는 **분리 유지**를 택한다.

### ④ PR 규약

- **제목:** 스프린트 번호 포함 — `S11 — 배포 P0 + fmt 정규화 + 3 OS CI 워크플로`
- **본문 필수 항목:** ① 게이트 실행 출력(테스트 수·clippy·fmt) ② 미검증 항목 ③ 이월 항목 ④ 되돌리기 경계(커밋 목록 + 해시). 수치는 **실행 출력만** 적는다(추정 금지 — 원장 규칙 3).
- **CI:** PR 에서 3 OS 잡 + fmt 게이트가 돌아야 머지 후보다. 실패는 `S11-3` 목록에 기록한다.
- **머지 방식:** **squash 금지 · merge commit 사용** — 커밋 4개의 되돌리기 경계를 보존한다.
- **머지 판정:** 사용자(저장소 소유자). 에이전트는 PR 생성까지만 수행한다.

### ⑤ 도구 제약과 대안

| 제약 | 실측 | 대안 |
|---|---|---|
| `gh` CLI 부재 | `command -v gh` → 없음 | ① `apt install gh` + `gh auth login`(최초 1회 브라우저 인증 — **사용자 동작 필요**) ② 브랜치 push 후 사용자가 웹 UI 에서 PR 생성(클릭 1회) |
| `main` 보호 규칙 | 저장소 Settings 소관 | **사용자만** 설정 가능. S11 종료 후 "필수 상태 검사" 적용 권장 |
| GitHub Actions 접근 | 저장소 소유자 권한 | CI 로그는 사용자가 전달하거나 PR 화면에서 확인 |

**PR 생성 수단 결정:** ① 은 인증 1회가 필요하고 ② 는 즉시 가능하다. **②를 기본으로 하고**, 반복 작업이 잦아지면 ①로 전환한다(전환 시점은 S11 머지 후).

---

## 전환: Linux 우선 슬라이스 (2026-12-28 사용자 판단)

> **상황:** Windows 검증이 현재 불가(로컬 실행 환경 없음, CI 로그는 사용자 확인 필요) → **Linux 수직 슬라이스(`.deb`)를 먼저 완성**한다.
> **원칙:** Linux 슬라이스는 **3 OS 설계의 부분집합**으로 구현한다 — 공용 부품(버전 파생·`packaging/` 레이아웃·release 프로파일)은 나중에 Windows/macOS 를 붙일 때 재작업이 없도록 OS 중립으로 둔다.

### 상태 변경

| 항목 | 변경 |
|---|---|
| Sprint 11 | 종료 조건을 잠정 완화 — **ubuntu 게이트 + fmt 게이트 = Linux 확정**. Windows/macOS 는 `[Blocked]`(사유: 현재 실행 불가)로 원장 상주. CI 워크플로는 그대로 유지하므로 로그가 오면 즉시 재개 |
| `S12-5`(tar.gz) | **생략** — `.deb` 가 상위집합(바이너리 + 메타데이터 + 라이선스)이므로 중복 산출물 |
| `S13-1`(.deb) | **앞당김** — 이번 착수분에 포함 |

### Linux 슬라이스 스코프

| ID | 항목 |
|---|---|
| `L-1` | 배포 ADR(Linux 결정분) — 패키지명·표시명·Maintainer·버전 표기·아이콘·섹션/카테고리 |
| `L-2` | `packaging/` 레이아웃 + 아이콘 원본 1벌 → hicolor 파생(SVG + 256/128/48 PNG). `.ico`·`.icns` 는 보류(디렉터리만 예약) |
| `L-3` | 버전 파생 단일 지점 — 스크립트가 `[workspace.package].version` 을 읽는다(하드코딩 0) |
| `L-4` | `[profile.release]` 정리(`strip`·`lto`·`codegen-units`) + 43 MiB 기준선 대비 크기 표 |
| `L-5` | `.deb` 생성 — `control`(Depends 는 **`dpkg-shlibdeps` 자동 산출**, 수동 매핑 금지 — noble/bookworm 패키지명이 다르다) · `.desktop`(`Exec=pgml_editor %F`, `MimeType=application/x-pgml`) · MIME xml · hicolor · `/usr/share/doc/pgml-editor/`(LICENSE·THIRD_PARTY_NOTICES·copyright) · AppStream metainfo |
| `L-6` | 검증 게이트(아래 표) |

### 검증 게이트 (로컬 실측 가능 — 도구 확인됨)

| 게이트 | 수단 | 가용성 |
|---|---|---|
| 데스크톱 항목 규격 | `desktop-file-validate` | ✅ |
| AppStream 메타데이터 | `appstreamcli validate` | ✅ |
| 패키지 구조 | `dpkg-deb -I` · `-c` · `--root-owner-group --build` | ✅ (fakeroot 불필요) |
| 격리 실행 | `bwrap`(userns OK) 추출 루트에서 `pgml_editor --version` | ✅ |
| 실제 설치 | `docker run --rm -v $PWD:/w:ro debian:bookworm-slim` → `apt-get install /w/*.deb` | ✅ (이미지 pull 네트워크 필요) |
| MIME 등록 | `gio mime application/x-pgml` | ✅ |
| 정적 패키지 검사 | `lintian` | ❌ 미설치 — `apt install` 가능하면 선택 실행 |

### 브랜치 전략 (스택 PR) — CI 취소 방지

- 지금 도는 CI 는 `chore/s11-packaging-foundation` 의 실행이다. 그 브랜치에 push 하면 `concurrency: cancel-in-progress` 로 **취소**된다.
- 이번 작업은 새 브랜치 `feat/linux-deb-packaging` 에서 진행하고 PR base 를 `chore/s11-packaging-foundation` 으로 두는 **스택 PR** 로 올린다(concurrency 그룹이 ref 별로 달라 동시 실행이 서로 취소되지 않는다).
- PR #1 머지 후 PR #2 의 base 를 `main` 으로 전환한다.

### 결정 목록 (축소 — 기본값 제안)

| 결정 | 제안 기본값 |
|---|---|
| deb 패키지명 / 표시명 | `pgml-editor` / `PGML Editor` |
| Maintainer | `Toptimus-47 <toptimus47@gmail.com>` (git config 값 — 이메일 노출 동의 확인 필요) |
| 버전 표기 | 앱 `0.1.0` · 태그 `v0.1.0` · deb `0.1.0-1` |
| Debian 섹션 / XDG 카테고리 | `editors` / `Utility;TextEditor;` |
| 아이콘 | 임시 아이콘 생성(원본 SVG/PNG 주시면 교체) |
