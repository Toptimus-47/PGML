# Sprint 12 — 패키징 결정 기록 (Linux 우선 슬라이스)

> **상태:** 2026-12-28 착수. Linux(`.deb`) 결정 확정 · Windows/macOS 항목은 `[보류]`.
> **정본 계획:** [`plans/sprint11_14_packaging_plan.md`](sprint11_14_packaging_plan.md) — 전환 절(Linux 우선 슬라이스)
> **자산·빌드 진입점:** [`packaging/README.md`](../packaging/README.md) · [`packaging/linux/build_deb.sh`](../packaging/linux/build_deb.sh)

## 1. 결정 (`D-L*`)

| ID | 결정 | 값 | 근거 |
|:--:|---|---|---|
| `D-L1` | 패키지명 / 표시명 | `pgml-editor` / `PGML Editor` | 실행 파일·패키지명은 Debian 관례상 소문자 하이픈. 표시명은 UI·About·README 와 동일 |
| `D-L2` | Maintainer | `Toptimus-47 <toptimus47@gmail.com>` | `git config` 값. **이메일 노출 동의 확인 필요**(사용자 확인 항목) |
| `D-L3` | 버전 표기 | 앱 `0.1.0` · deb `0.1.0-1` · 태그 `v0.1.0` | 데비안 개정 번호(`-1`)는 패키징 스크립트 개정용. 앱 버전의 정본은 `[workspace.package].version` |
| `D-L4` | 섹션 / XDG 카테고리 | `Section: editors` / `Categories=Utility;TextEditor;` | MainCategory 필수 규칙 충족, 텍스트 편집기 분류 |
| `D-L5` | Depends 산출 | **`dpkg-shlibdeps` 자동** | 배포판별 라이브러리 패키지명 차이(noble `t64` 전환)를 수동 매핑으로 감당할 수 없다 |
| `D-L6` | 아이콘 | `hicolor/scalable/apps/pgml-editor.svg` 1벌 | 이 환경에 SVG→PNG 변환기가 없다(`rsvg-convert`·`inkscape`·`convert` 부재). SVG 를 원본으로 유지하고 PNG 파생은 후속 |
| `D-L7` | `metadata_license` | `CC0-1.0` (metainfo) · `GPL-3.0-or-later` (앱) | AppStream 은 메타데이터 라이선스를 별도로 요구한다 |
| `D-L8` | 파일 연결 | `.desktop` `Exec=pgml-editor %F` + MIME `application/x-pgml` (`*.pgml`) | CLI 계약(P0 `cli.rs`)이 이미 파일 인자를 받으므로 `.desktop` 만 연결하면 동작한다 |
| `D-L9` | 실행 파일 설치명 | `/usr/bin/pgml-editor` | Debian 관례. CLI `--help` 사용법 문자열도 `pgml-editor` 로 정렬 |
| `D-L10` | 산출물 위치 | `.local_data/packaging/` | 워크스페이스 규칙(로컬 산출물 격리) |

### 사용자 확인 대기
- `D-L2` 이메일 노출 동의 여부
- `D-L6` 임시 아이콘 수용 여부(원본 SVG/PNG 제공 시 교체)

## 2. 보류 항목 (`[보류]`)

| 항목 | 사유 |
|---|---|
| Windows ZIP · 설치본 · macOS `.app` · dmg | Windows/macOS 빌드 검증 불가(S11 `[Blocked]`) |
| `.ico` · `.icns` 파생 | 변환기 부재 + 위 OS 보류에 종속 |
| PNG 크기별 아이콘 | 변환기 부재 |
| `lintian` 정적 검사 | 미설치 (`apt install` 가능 시 선택 실행) |
| 서명·공증 | 인증서 미보유 전제 |

## 3. 검증 게이트

> 수치·출력은 **실행 결과만** 기록한다(원장 규칙 3). 아래 표의 값은 실행 후 갱신한다.

산출물: `.local_data/packaging/pgml-editor_0.1.0-1_amd64.deb` (14 MiB)

| 게이트 | 명령 | 결과 (실행 출력) |
|---|---|---|
| 데스크톱 항목 | `desktop-file-validate <stage>/usr/share/applications/pgml-editor.desktop` | **통과** (출력 없음 = 오류·경고 0) |
| AppStream | `appstreamcli validate --no-net <stage>/usr/share/metainfo/io.github.toptimus47.pgml-editor.metainfo.xml` | 최초 실행에서 `W: cid-desktopapp-is-not-rdns` **지적 → id 를 역DNS 로 수정 후 "✔ 유효성 검사에 성공했습니다."** |
| 패키지 정보 | `dpkg-deb -I` · `dpkg-deb -c` | control 13줄. Depends 자동 산출 = `libc6 (>= 2.39), libfontconfig1 (>= 2.12.6), libfreetype6 (>= 2.10.1), libgcc-s1 (>= 4.2), libstdc++6 (>= 9)` · Installed-Size 33116 KiB · 수록 파일: `/usr/bin/pgml-editor`, `.desktop`, mime xml, metainfo, hicolor svg, doc 4종(copyright·LICENSE·THIRD_PARTY_NOTICES·changelog.Debian.gz) |
| 격리 실행 | `dpkg-deb -x` 후 `usr/bin/pgml-editor --version` | `PGML Editor 0.1.0` · `--help` → `USAGE: pgml-editor [OPTIONS] [FILE]` |
| 실제 설치 | `docker run --rm ubuntu:24.04` → `apt-get install /w/pgml-editor_0.1.0-1_amd64.deb` | **`Status: install ok installed`** · `Version: 0.1.0-1` · `Installed-Size: 33116` · `pgml-editor --version` → `PGML Editor 0.1.0` |
| MIME 등록 | 컨테이너에 `shared-mime-info`·`desktop-file-utils`·`libglib2.0-bin` 설치 후 `gio mime application/x-pgml` | **기본 앱 = `pgml-editor.desktop`**(Registered·Recommended 동일) · `mimeinfo.cache` 에 등록 · 설치본 `desktop-file-validate` OK · MIME DB 등재(`globs2` 1건 · `types` 1건) |
| 크기 | `[profile.release]` 적용 전후 | 바이너리 **43 MiB → 33 MiB (−23%)** · `.deb` **14 MiB** |

**미측정(정직 기록):** `[profile.release]` 적용 전후의 **빌드 시간 비교는 측정하지 않았다** — 공정 비교에는 양쪽 전체 클린 재빌드가 필요하다.
**미검증:** GUI 창 열림·파일 더블클릭 육안 확인(디스플레이·`xvfb-run` 부재). `lintian` 정적 검사(미설치).
**코드 게이트(같은 브랜치):** `cargo fmt --all -- --check` rc=0 · `cargo clippy --workspace --all-targets -- -D warnings` 경고 0 · `cargo test --workspace` **483 passed / 0 failed / 3 ignored**

## 4. 위험

| 위험 | 대응 |
|---|---|
| `gates` CI 잡 취소 | 이 브랜치(`feat/linux-deb-packaging`)에 push 해도 `concurrency` 그룹이 ref 별로 달라 PR #1 실행은 취소되지 않는다 |
| `.desktop` 의 `MimeType` 미등록 경고 | 검증 호스트 MIME DB 에 `application/x-pgml` 이 없으면 경고가 날 수 있다 — 패키지 설치 후 `gio mime` 로 확인한다 |
| metainfo 버전 불일치 | `@VERSION@`·`@DATE@` 를 빌드 스크립트가 치환(하드코딩 0) |
| 아이콘 품질 | 현재 임시 SVG — 사용자 원본 수령 시 교체 |

## 5. 툴체인 승격 재측정 — 1.92.0 → 1.101.0

**Why 승격했는가:** P0-4 로 넣은 채널 1.92.0 은 MSRV 근거(`Cargo.toml` 에 `rust-version` 없음)가
없이 그 시점 환경값을 박은 것이었고, 12개월 노후화됐다. 편집기 계층은 `/usr/bin/rust-analyzer`
(rustup 프록시)가 그 툴체인에 `rust-analyzer` 컴포넌트가 없어 실패 → 확장 번들 서버(0.3.3113)로
폴백했고, sysroot 는 1년 전 std 를 가리켰다. 승격과 함께 `components` 에 `rust-analyzer`·`rust-src`
를 추가해 편집기가 같은 툴체인을 쓰게 했다.

| 항목 | 1.92.0 (이전) | 1.101.0 (승격 후) |
|---|---|---|
| `rustc` / `cargo` | 1.92.0 (2025-12-08) | 1.101.0 (2026-12-22) / 1.101.0 (2026-12-16) |
| 편집기 | `rustup which rust-analyzer` 실패 | `rust-analyzer 1.101.0 (4fe83d8 2026-12-22)` |
| `cargo test --workspace` | 483 passed / 0 failed / 3 ignored | **483 passed / 0 failed / 3 ignored** |
| `cargo clippy --all-targets` | 경고 0 | 0 → **신규 경고 4건 해소 후 0** |
| `cargo fmt --all -- --check` | rc=0 | rc=0 |
| 바이너리 | 33 MiB (Installed-Size 33116 KiB) | **31.16 MiB** (32,671,120 B · Installed-Size 32048 KiB) |
| `.deb` | 14 MiB | **13.66 MiB** (14,319,084 B) |
| Depends (`dpkg-shlibdeps`) | 5종 | **동일 5종** |
| `desktop-file-validate` / `appstreamcli validate` | 통과 | 통과 |
| `docker run ubuntu:24.04` 설치 | `install ok installed` | `install ok installed` · `0.1.0-1` · 32048 KiB · `pgml-editor --version` → `PGML Editor 0.1.0` |

**승격이 드러낸 신규 진단 4건(모두 해소):**

| 진단 | 위치 | 처리 |
|---|---|---|
| `clippy::unnecessary_sort_by` | `pgml_editor/src/recent.rs` `normalize` | `sort_by_key(|e| Reverse(e.opened_at_ms))` — 안정 정렬 유지, 순서 동치 |
| `unused dependency bumpalo` | `pgml_editor/Cargo.toml` | 제거 (소스 참조 0건 · `Cargo.lock` 의존 간선 1줄 감소) |
| `unused dependency slint-build` | `pgml_editor/Cargo.toml [dependencies]` | 중복 선언 제거(`[build-dependencies]` 만 유지) |
| `package.homepage is redundant with package.repository` ×2 | `Cargo.toml` · `pgml_editor/Cargo.toml` · `pgml/Cargo.toml` | `homepage` 제거(저장소 URL 과 동일값) |

**미측정:** 승격 전후 릴리스 빌드 시간 비교(§3 의 미측정 항목과 동일 사유). `lintian` 정적 검사(미설치).
