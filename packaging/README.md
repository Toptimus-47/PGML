# packaging/ — 배포 자산과 빌드 진입점

> **역할:** 패키징 자산의 **단일 출처**와 OS별 배치 규칙. 여기 없는 자산은 배포물에 들어가지 않는다.
> **정본 계획:** [`plans/sprint11_14_packaging_plan.md`](../plans/sprint11_14_packaging_plan.md) · **결정 기록:** [`plans/sprint12_packaging_decision_record.md`](../plans/sprint12_packaging_decision_record.md)

## 디렉터리

```
packaging/
├── icons/pgml-editor.svg        아이콘 원본 1벌 (모든 OS 파생의 출처)
├── linux/                       Debian 계열 패키징 자산
│   ├── build_deb.sh             .deb 빌드 진입점 (로컬·CI 공용)
│   ├── pgml-editor.desktop      데스크톱 항목 (Exec=pgml-editor %F)
│   ├── pgml-editor.mime.xml     MIME 형식 application/x-pgml
│   ├── pgml-editor.metainfo.xml AppStream 메타데이터 (@VERSION@ 치환)
│   └── copyright               Debian machine-readable copyright
└── windows/ · macos/            예약(미구현) — S12-6 / S12-7 에서 채운다
```

## 배치 매핑 (설치 트리)

| 자산 | Linux 설치 경로 | 상태 |
|---|---|---|
| `target/release/pgml_editor` | `/usr/bin/pgml-editor` | ✅ |
| `linux/pgml-editor.desktop` | `/usr/share/applications/pgml-editor.desktop` | ✅ |
| `linux/pgml-editor.mime.xml` | `/usr/share/mime/packages/pgml-editor.xml` | ✅ |
| `linux/pgml-editor.metainfo.xml` | `/usr/share/metainfo/pgml-editor.metainfo.xml` | ✅ |
| `icons/pgml-editor.svg` | `/usr/share/icons/hicolor/scalable/apps/pgml-editor.svg` | ✅ |
| `linux/copyright` · `LICENSE` · `THIRD_PARTY_NOTICES` | `/usr/share/doc/pgml-editor/` | ✅ |
| `changelog.Debian.gz` | `/usr/share/doc/pgml-editor/` | ✅ (스크립트 생성) |

## 규칙

1. **버전은 한 곳에서만 나온다.** 스크립트가 루트 [`Cargo.toml`](../Cargo.toml) 의 `[workspace.package].version` 을 읽어
   `.deb` 파일명·`control`·`metainfo.xml` 에 주입한다 — 버전 문자열을 스크립트·자산에 하드코딩하지 않는다.
2. **의존성은 손으로 적지 않는다.** `Depends` 는 `dpkg-shlibdeps` 로 산출한다 — 배포판마다 라이브러리
   패키지명이 다르다(Ubuntu 24.04 의 `t64` 전환 대비).
3. **산출물은 `.local_data` 에만.** 워크스페이스 규칙상 로컬 빌드 산출물은 `/.local_data` 밖에 두지 않는다.
4. **아이콘 파생은 변환기가 있을 때만.** 이 환경에 `rsvg-convert`·`inkscape`·`convert` 가 없어 현재는
   `hicolor/scalable/apps` 의 SVG 한 벌만 배포한다. PNG 크기별 파생은 변환기 확보 또는 사용자 PNG 원본
   제공 시 추가한다(두 표현의 출처가 갈리지 않도록 SVG 를 원본으로 유지).

## 사용법

```sh
packaging/linux/build_deb.sh          # .local_data/packaging/pgml-editor_<ver>-1_<arch>.deb
```
