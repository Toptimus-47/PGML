#!/usr/bin/env bash
# PGML Editor — Linux .deb 패키지 빌더 (Sprint 12/13 Linux 슬라이스)
#
# Why 스크립트인가: 로컬과 CI 가 **같은 절차**를 호출해야 "로컬 성공·CI 실패" 괴리가 없다.
# Why /.local_data 인가: 워크스페이스 규칙상 로컬 빌드 산출물은 `.local_data` 밖에 두지 않는다.
# Why dpkg-shlibdeps 인가: 배포판마다 라이브러리 패키지명이 다르다(Ubuntu 24.04 t64 전환) —
#   Depends 를 손으로 적으면 한쪽에서만 설치되는 패키지가 나온다.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

PACKAGE="pgml-editor"
# AppStream component id — 역DNS. 파일명도 이 값과 일치시킨다(appstreamcli 1.0 요구).
APP_ID="io.github.toptimus47.pgml-editor"
MAINTAINER="Toptimus-47 <toptimus47@gmail.com>"   # ADR S12 `D-L1`
DEB_REVISION="1"
OUT_DIR="$REPO_ROOT/.local_data/packaging"
STAGE="$OUT_DIR/deb-stage"
ARCH="$(dpkg --print-architecture)"

log() { printf '[deb] %s\n' "$*"; }

# ── ① 버전 파생 단일 지점 ─────────────────────────────────────────
# Why awk 파싱인가: 버전의 정본은 `[workspace.package].version` 하나뿐이다 —
#   스크립트·자산·파일명 어디에도 버전 문자열을 하드코딩하지 않는다.
VERSION="$(awk '
  /^\[workspace\.package\]/ { in_pkg = 1; next }
  /^\[/                     { in_pkg = 0 }
  in_pkg && $1 == "version" { gsub(/"/, "", $3); print $3; exit }
' Cargo.toml)"
if [ -z "${VERSION:-}" ]; then
  echo "error: Cargo.toml 의 [workspace.package].version 을 읽지 못했습니다" >&2
  exit 1
fi
DEB_VERSION="${VERSION}-${DEB_REVISION}"

log "version=${DEB_VERSION} arch=${ARCH}"

# ── ② release 빌드 ────────────────────────────────────────────────
log "release 빌드"
cargo build --release --locked -p pgml_editor
BIN="$REPO_ROOT/target/release/pgml_editor"
if [ ! -x "$BIN" ]; then
  echo "error: $BIN 이 없습니다" >&2
  exit 1
fi

# ── ③ 스테이징 트리 ───────────────────────────────────────────────
log "스테이징 트리 구성"
rm -rf "$STAGE"
install -d "$STAGE/DEBIAN" \
           "$STAGE/usr/bin" \
           "$STAGE/usr/share/applications" \
           "$STAGE/usr/share/mime/packages" \
           "$STAGE/usr/share/metainfo" \
           "$STAGE/usr/share/icons/hicolor/scalable/apps" \
           "$STAGE/usr/share/doc/$PACKAGE"

install -m 0755 "$BIN"                              "$STAGE/usr/bin/$PACKAGE"
install -m 0644 packaging/linux/pgml-editor.desktop "$STAGE/usr/share/applications/"
install -m 0644 packaging/linux/pgml-editor.mime.xml "$STAGE/usr/share/mime/packages/$PACKAGE.xml"
install -m 0644 packaging/icons/pgml-editor.svg     "$STAGE/usr/share/icons/hicolor/scalable/apps/"
install -m 0644 packaging/linux/copyright           "$STAGE/usr/share/doc/$PACKAGE/copyright"
install -m 0644 LICENSE                             "$STAGE/usr/share/doc/$PACKAGE/LICENSE"
install -m 0644 THIRD_PARTY_NOTICES                 "$STAGE/usr/share/doc/$PACKAGE/THIRD_PARTY_NOTICES"

# metainfo: 버전·날짜를 치환한다(자산에 버전을 하드코딩하지 않는다)
BUILD_DATE="$(date -u +%Y-%m-%d)"
sed -e "s/@VERSION@/${VERSION}/g" -e "s/@DATE@/${BUILD_DATE}/g" \
  "packaging/linux/${APP_ID}.metainfo.xml" \
  > "$STAGE/usr/share/metainfo/${APP_ID}.metainfo.xml"
chmod 0644 "$STAGE/usr/share/metainfo/${APP_ID}.metainfo.xml"

# changelog.Debian.gz — Debian 관례상 gzip 압축 필수
{
  printf '%s (%s) unstable; urgency=medium\n\n' "$PACKAGE" "$DEB_VERSION"
  printf '  * Release %s.\n\n' "$VERSION"
  printf ' -- %s  %s\n' "$MAINTAINER" "$(date -R)"
} | gzip -9n > "$STAGE/usr/share/doc/$PACKAGE/changelog.Debian.gz"
chmod 0644 "$STAGE/usr/share/doc/$PACKAGE/changelog.Debian.gz"

# ── ④ Depends 자동 산출 ────────────────────────────────────────────
log "Depends 산출 (dpkg-shlibdeps)"
SHLIB_TMP="$(mktemp -d)"
trap 'rm -rf "$SHLIB_TMP"' EXIT
mkdir -p "$SHLIB_TMP/debian"
printf 'Source: %s\n\nPackage: %s\nArchitecture: any\n' "$PACKAGE" "$PACKAGE" > "$SHLIB_TMP/debian/control"
SHLIBS="$(cd "$SHLIB_TMP" && dpkg-shlibdeps -O "$STAGE/usr/bin/$PACKAGE" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')"
if [ -z "$SHLIBS" ]; then
  echo "error: dpkg-shlibdeps 가 Depends 를 산출하지 못했습니다" >&2
  exit 1
fi

# ── ⑤ control ─────────────────────────────────────────────────────
INSTALLED_SIZE="$(du -sk "$STAGE/usr" | cut -f1)"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: $PACKAGE
Version: $DEB_VERSION
Section: editors
Priority: optional
Architecture: $ARCH
Depends: $SHLIBS
Installed-Size: $INSTALLED_SIZE
Maintainer: $MAINTAINER
Homepage: https://github.com/Toptimus-47/PGML
Description: PGML (PilGi Markup Language) document editor
 Native desktop editor for PGML documents built with Rust and Slint.
 It provides hybrid WYSIWYG line editing, tables, code blocks, block quotes,
 footnotes and nested lists, with export to PDF, HTML and Markdown.
EOF
chmod 0644 "$STAGE/DEBIAN/control"

# ── ⑥ 검증 게이트 (패키징 전에 실패를 잡는다) ──────────────────────
log "게이트: desktop-file-validate"
desktop-file-validate "$STAGE/usr/share/applications/$PACKAGE.desktop"

if command -v appstreamcli >/dev/null 2>&1; then
  log "게이트: appstreamcli validate"
  appstreamcli validate --no-net "$STAGE/usr/share/metainfo/${APP_ID}.metainfo.xml"
else
  log "게이트 건너뜀: appstreamcli 미설치"
fi

# ── ⑦ 빌드 ────────────────────────────────────────────────────────
DEB="$OUT_DIR/${PACKAGE}_${DEB_VERSION}_${ARCH}.deb"
mkdir -p "$OUT_DIR"
log "dpkg-deb --build"
dpkg-deb --root-owner-group --build "$STAGE" "$DEB" >/dev/null

log "완료: $DEB ($(du -h "$DEB" | cut -f1))"
echo "$DEB"
