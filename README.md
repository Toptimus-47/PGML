# PGML Editor

PGML (PilGi Markup Language) 명세를 기반으로 작성된 문서를 실시간으로 편집하고 렌더링하는 전용 데스크톱 에디터입니다. 웹뷰(WebView)에 의존하지 않고 Rust와 Slint 네이티브 UI를 활용하여 가볍고 빠르며, 하이브리드 WYSIWYG 편집 경험을 제공합니다.

---

## 🛠 Tech Stack

- **Core/Backend:** Rust (Edition 2024)
- **UI Framework:** [Slint](https://slint.dev/) (v1.17.1)
- **PDF Generation:** `printpdf` (v0.10.0)
- **Asynchronous Runtime:** `tokio`
- **Testing:** `mockall`, `rstest`

---

## 🏗 Architecture & Core Features

### 1. 하이브리드 WYSIWYG (Line-based Hybrid WYSIWYG)
- **포커스 제어:** 편집 중인 활성 라인에만 텍스트 입력창(`TextInput`)을 띄우고, 비활성 라인은 파싱된 서식이 적용된 `Text` 렌더러로 노출합니다.
- **키보드 탐색 가로채기:** Slint의 `key-pressed` 이벤트 가로채기를 통해 위/아래 방향키 이동, 엔터 키에 의한 라인 분할(Split), 백스페이스에 의한 라인 병합(Merge) 등 원활한 문서 탐색 및 편집을 지원합니다.

### 2. 순수 Native UI 기반 렌더링
- 웹 기반(Tauri 등) 렌더러로 전환하지 않고 Slint 자체 컴포넌트(Native UI)만을 사용하여 리소스 점유율을 최소화합니다.
- HTML 태그 충돌 등의 파싱 제약을 극복하기 위해 자체적인 4원화 분기 처리 등 커스텀 렌더러 아키텍처를 운용합니다.

### 3. 선언적 PDF 내보내기
- `printpdf` v0.10.0의 오퍼레이션(`Op`) 기반 선언적 문서 생성 API를 도입하여, 다중 페이지 처리와 외부 한글 TrueType 폰트 연동이 완벽하게 지원되는 PDF 출력 파이프라인을 구축했습니다.

---

## 🎨 UI / UX 디자인 테마

**Biophilic Minimalism** (자연친화적 미니멀리즘) 가이드를 따릅니다.
- **색상 팔레트:** Pastel Sky Blue, Calm Green 등의 편안한 색감을 주로 사용합니다.
- **그림자 (Elevation):** 어두운 회색조 섀도를 배제하고 `rgba(163, 204, 163, 0.15)` 같은 파스텔 톤 섀도를 사용하여 투명하고 가벼운 깊이감을 줍니다.
- **여백 (Spacing):** `space-md (16px)`, `space-lg (24px)`, `space-xl (32px)` 단계로 넉넉한 공간감을 확보하여 시각적 피로도를 낮춥니다.

---

## 📚 프로젝트 문서

**커밋되는 정본은 두 디렉터리에만 있습니다.** 아래 표의 링크는 체크아웃에서 실제로 열립니다.

| 위치 | 성격 | 주요 파일 |
|---|---|---|
| [`docs/`](docs) | 명세·아키텍처 정본 (SSOT) | [`API.md`](docs/API.md) · [`ARCHITECTURE.md`](docs/ARCHITECTURE.md) · [`LANGUAGE_SPEC.md`](docs/LANGUAGE_SPEC.md) · [`MIGRATION_GUIDE.md`](docs/MIGRATION_GUIDE.md) |
| [`plans/`](plans) | 스프린트 결정 기록(ADR)·회고·상태 원장 | [`project_backlog.md`](plans/project_backlog.md)(상태 원장 · 정본) · [`sprint8_decision_record.md`](plans/sprint8_decision_record.md) · [`sprint8_retrospective.md`](plans/sprint8_retrospective.md) |

> **`Documents/` 는 저장소에 존재하지 않는다.** SDLC 단계 문서(`01_planning.md`~`06_deployment.md`)·SDD·일부 회고는 **로컬 전용 작업 디렉터리**로 관리되며 [`.gitignore`](.gitignore:43) 로 커밋 대상에서 제외된다. 따라서 커밋되는 문서에서 이 경로를 **클릭 링크로 쓰지 않는다**(경로 위생 규칙: [`plans/project_backlog.md`](plans/project_backlog.md) 원장 운영 규칙 5).
>
> **PGML 문법 정본은** [`docs/LANGUAGE_SPEC.md`](docs/LANGUAGE_SPEC.md) 이다. 구 `Documents/PGML_Specification.md` 는 로컬 전용이며 커밋본이 아니다.
