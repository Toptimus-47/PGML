# 남은 작업 계획 — 각주 본문 표시 · 미리보기 축소 · 명명색 표

> 선행 보고서: [`plans/mola_rendering_fix_report.md`](mola_rendering_fix_report.md)
> 현재 상태: 확정 결함 6건 수정 완료(`cargo test --workspace` 전체 통과)
> 이 문서는 **남은 3개 트랙**의 결정 지점·단계·검증을 정의한다.

## 결정 기록 (권장안 채택)

| 결정 | 채택 | 근거 | 채택하지 않은 안 | 재검토 조건 |
|---|---|---|---|---|
| **D1** 각주 본문 표시 | **A — 문단 인라인** | raw 1줄 = `ProcessedLine` 1줄 계약(ADR-S5 §2.2-6)과 편집 좌표계를 그대로 둔다. `SpanData` 필드 추가 0 — 마커 스팬(`text=""`)과 본문 스팬(`text=본문`)이 모두 `footnote=Some(idx)` 를 실으므로 표시 계층이 `text.is_empty()` 로 구분한다 | B(문서 끝 가상 줄) — `is_virtual` 필드 + 편집 차단 가드 + 줄 번호 거터 예외가 필요하고, 각주 섹션은 HTML/PDF 가 이미 담당한다. C(현행 유지) — 뷰어·미리보기에서 각주 본문이 사라져 같은 불만이 재발 | 인라인 본문이 문단 길이를 2배 이상 늘려 읽기 흐름을 해치는 문서가 실제로 보고되면 "각주 접기" 토글 또는 B 안 재검토 |
| **D2** 미리보기 축소 | **b — 경량 미리보기 렌더러** | 카드 미리보기의 목적은 식별이고 레이아웃 재현이 아니다. 비용·겹침 위험·폰트 흐림이 모두 작아진다 | a(`EditorCanvas` + `scale-factor`) — 래핑 예산 배율 계약 확장 + 문서 전체 레이아웃 비용이 남는다 | 미리보기가 "문서 모양 그대로"를 요구하는 UX 결정이 내려지면 a 로 전환하고 `content-width × scale` 계약을 추가 |

## 0. 현황 (근거)

| 트랙 | 상태 | 근거 |
|---|---|---|
| R1 각주 **본문** 표시 | 미구현 | 마커는 복구됐지만(`SpanData.footnote`), 각주 블록은 `start_line=0` 이라 `render_with_raw_lines` 순회 범위(raw_lines 길이) 밖 → `ui/misc.rs::render_footnote_block` 은 **도달 불가 죽은 코드** |
| R2 목록 화면 카드·미리보기 축소 | 차단 | 이 워크스페이스 UI 컴포넌트 16종에 카드 그리드·축소 렌더러 없음. `git status` 에 UI 파일 변경 없음 |
| R3 명명색 표 단일화 + 문서화 | 보류 | Slint `green` 을 CSS 기준 (0,128,0) 으로 바꿔 HTML·PDF 와 정렬됐지만, 표가 3곳(`editor_adapter.rs` 30종·`pdf_renderer.rs` 9종·HTML 은 CSS 위임)에 흩어져 있고 스펙에 목록이 없다 |

## 1. R1 — 각주 본문 표시 (결정 D1 필요)

### 선택지

| 안 | 방식 | 1:1 매핑(ADR-S5 §2.2-6) | 인터페이스 변경 | 비용 | 비고 |
|---|---|---|---|---|---|
| **A (권장)** | 문단 인라인 — `FootnoteRef(idx)` 스팬 뒤에 각주 본문 스팬을 이어 붙임 | 유지 | 없음(기존 `footnote` 필드 재사용) | 낮음 | 편집 좌표계·줄 번호 불변. 뷰어에서도 본문이 보임 |
| B | 문서 말미 각주 섹션(가상 줄) | 깨짐(가상 줄 추가) | `LineData`/`ProcessedLine` 에 `is_virtual` 추가 + ADR | 높음 | HTML/PDF 와 시각적으로 가장 유사. 편집 차단 가드·줄 번호 거터 처리 필요 |
| C | 현행 유지(편집 중에만 보임) | 유지 | 없음 | 0 | 뷰어·미리보기에서 각주 본문이 사라져 같은 불만이 재발 |

### 왜 A 인가

- 파서·AST·편집 좌표계를 건드리지 않는다. raw 1줄 = `ProcessedLine` 1줄 계약이 그대로라 줄 번호·캐럿·매핑 회귀 위험이 없다.
- 각주 본문은 원문(raw)에 이미 존재하므로 정보 손실이 없고, 편집 중 원문 흐름과도 일치한다.
- 스팬 계약과 정합: **마커 스팬은 `text=""` + `footnote=Some(idx)`**(기존 파서 계약), **본문 스팬은 `text=본문` + `footnote=Some(idx)`** → 표시 계층은 `text.is_empty()` 로 마커/본문을 구분하므로 `SpanData` 필드 추가가 필요 없다.

### 단계 (A 확정 시)

1. **스펙 정합** — `docs/LANGUAGE_SPEC.md` §1.8 에 "편집기 표시 규칙: 각주 참조 위치에 본문을 인라인으로 표시하며, 원문은 보존된다" 추가. ADR-S5 §2.1 의 `footnote` 필드 의미를 "참조 마커 전용" → "각주 관련 스팬(마커=빈 텍스트, 본문=텍스트)"로 갱신.
2. **본문 표 추출** — `UIRenderer::render_with_raw_lines` 에서 `doc.blocks` 의 `BlockType::Footnote` 를 순서대로 모아 `Vec<String>`(인덱스 = `FootnoteRef` 번호) 생성. 라벨(`[반올림]`)이 있으면 본문 앞에 병기.
3. **스팬 삽입** — 렌더 후처리로, `footnote=Some(i)` 마커 스팬 **바로 뒤**에 `text = " " + 본문`, `footnote = Some(i)` 스팬 삽입. 한 줄에 여러 각주가 있으면 등장 순서대로.
4. **표시 계층** — `PGMLSpanRun`·표 셀에서 `run.footnote > 0 && run.text == ""` 이면 기존 `[n]` 상단첨자, `run.footnote > 0 && run.text != ""` 이면 작은 크기(`Theme.font-size-footnote` 상향 토큰)·보조 색으로 본문 렌더. 래핑 예산은 본문 길이를 포함하므로 자동 반영된다.
5. **죽은 코드 정리** — `ui/misc.rs::render_footnote_block`/`footnote_raw_line_count` 를 삭제하거나 "현재 경로 미사용" 주석으로 명시(둘 중 하나를 결정 기록에 남긴다).
6. **검증** — `render_fidelity_test` 에 ⓐ 참조 라인 스팬에 본문이 붙는다 ⓑ 마커 스팬은 여전히 `text=""` ⓒ `clean_text` 와 스팬 텍스트 연결이 일치한다(문자 보존 불변식) 3건 추가. `wrap_rows_test`·`italic_integrity_test` 회귀 0 확인.

### 리스크

- 각주 본문이 문단 흐름에 섞여 줄이 길어진다 → 래핑 예산이 폭 기반이라 자동 처리되지만, 각주가 긴 문서는 행 수가 늘어난다(뷰어 밀도 저하). 필요하면 "각주 본문 접기" 토글을 후속으로 둔다.
- `clean_text` 에 각주 본문이 포함되므로, `clean_text` 를 원문 요약으로 가정한 코드가 있으면 점검 필요(현재 사용처: 빈 스팬 폴백 렌더·주석 줄).

## 2. R2 — 목록 화면 카드·미리보기 축소 (차단 해제 + 결정 D2)

### 선행 조건 (소스 확보)

1. 스크린샷 A 를 만든 화면의 소유 프로젝트·경로 확인(이 워크스페이스 밖이면 그 저장소).
2. 확보 후 카드/미리보기 컴포넌트와 렌더 경로를 인벤토리화: 동일 `EditorCanvas` 재사용 여부, 축소 방식 유무, 카드 컨테이너의 `clip`/`spacing` 설정.

### 결정 D2 — 축소 방식

| 안 | 방식 | 장점 | 단점 |
|---|---|---|---|
| **D2-a** | 동일 `EditorCanvas` + `scale-factor` | 문서 레이아웃 그대로 재현 | 전체 레이아웃 계산 비용 유지, 축소 시 폰트 힌팅 흐림 |
| **D2-b (권장)** | 경량 미리보기 렌더러 — 상위 N블록을 텍스트 요약 + 표/코드 존재 표시 | 비용 낮음, 겹침 위험 최소, 카드 높이 예측 가능 | 축소된 문서 "레이아웃" 재현은 포기 |

### 단계 (D2 확정 후)

1. **카드 레이아웃 규칙** — 카드 컨테이너 `clip: true`, 텍스트 요소는 절대 좌표(`x`/`width`) 금지·레이아웃(`VerticalLayout`/`HorizontalLayout`)만 사용, 카드 내부 `spacing` 최소 `Theme.space-xs`, 제목 1줄 + 본문 N줄 구조로 고정.
2. **D2-b 선택 시** — `UIRenderer` 와 별개로 `PreviewRenderer`(신규): 문서 앞부분 N블록만 `clean_text` 요약 목록으로 반환(표는 "표 n×m", 코드는 언어/첫 줄). 카드 높이 상한 = `rows × line-height-body`.
3. **D2-a 선택 시** — 미리보기 인스턴스에 `scale-factor` 적용 + `clip: true` + 고정 높이. **래핑 예산은 `content-width × scale`** 을 전달해야 한다(현재 `canvas-width-changed` 계약은 배율 1 고정 → 배율 인지 인자 추가 필요).
4. **계약 테스트** — 카드 레이아웃 원문 검사(`clip: true`, 절대 좌표 금지, `spacing` 토큰) + 미리보기 산출물 불변식(행 수 상한, 빈 문서 처리, 표/코드 요약 형식).

## 3. R3 — 명명색 표 단일화 + 문서화

1. **단일 표** — `pgml::span` 에 `named_color(name: &str) -> Option<(u8,u8,u8)>` 를 추가(현재 `cmyk_to_rgb` 와 같은 자리). `editor_adapter::named_color_to_slint` 와 `pdf_renderer::named_color_to_rgb` 가 이 표를 쓰도록 교체 → 3경로(UI·PDF·HTML) 표류 불가.
2. **표 범위 확정** — CSS 기본 16색 + 자주 쓰는 이름(현재 UI 표 30종). HTML 이 CSS 위임이므로 표와 값이 CSS 명명색과 일치해야 한다.
3. **스펙 문서화** — `docs/LANGUAGE_SPEC.md` §2.6 에 지원 명명색 목록표와 "미지원 이름은 사용자 정의 이름으로 간주(편집기 표시는 검정 폴백)" 를 명시.
4. **마이그레이션 기록** — `docs/MIGRATION_GUIDE.md` 에 "Slint 경로 `green` 이 (0,255,0) → (0,128,0) 으로 HTML·PDF 와 정렬" 기록(저장소 내 `[C=green]` 사용처는 0건 — 확인 완료).
5. **검증** — 표 3경로 일치 테스트(같은 이름 → 같은 RGB, 대소문자 무시), 미지원 이름 폴백 테스트.

## 4. 실행 순서와 검증

```
R3 (표 단일화·문서)  ──►  R1 (각주 본문, D1=A 확정 후)  ──►  R2 (소스 확보 후, D2 확정)
   낮은 위험 · 즉시 가능        스펙 문구 선행 필요                외부 의존
```

- 각 트랙 종료 조건: `cargo test --workspace` 전체 통과 + 해당 계약 테스트 신규 추가 + 보고서 갱신.
- 보고서는 [`plans/mola_rendering_fix_report.md`](mola_rendering_fix_report.md) §4 를 트랙별로 갱신한다.
- WIP 1 원칙: 트랙 단위로 완료 후 다음 트랙 착수.
