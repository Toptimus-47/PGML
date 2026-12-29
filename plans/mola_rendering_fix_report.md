# Mola_mola 렌더링·레이아웃 수정 보고서

> 대상: `Mola_mola.pgml` 렌더링 결과 점검(스크린샷 2장 — 기록지 목록/상세)
> 범위: 확정 결함 6건 수정 + 차단 1건(목록 화면) 분리
> 검증: `cargo test --workspace` 전체 통과

## 1. 수정 전 원인 분석

### 1.1 상세 화면 — 내용 폭 붕괴 (주원인)

`editor.slint` 의 본문 배치가 거터를 **두 번** 뺐다.

```slint
property <length> content-gutter: max(Theme.space-sm, (flickable.width - Theme.content-max-width) / 2);
lines-layout := VerticalLayout {
    width: parent.width - root.content-gutter * 2;   // ① 폭에서 뺌
    padding-left: root.content-gutter;               // ② 패딩으로 또 뺌
    padding-right: root.content-gutter;
}
```

실제 내용 폭 = `W - 4g`. 거터가 `(W - 960)/2` 이므로 `W - 2(W - 960) = 1920 - W` —
**창이 넓을수록 본문이 좁아지고** 1920px 에서 0px 이 된다.

| 캔버스 폭 | 수정 전 내용 폭 | 정상 |
|---|---|---|
| 1346 | 574px | 960px |
| 1600 | 320px | 960px |
| 1664 (1920 − 사이드바 256) | 256px | 960px |
| 1920 | 0px | 960px |

스크린샷 실측: 콘텐츠 열 `x=51..240` (폭 ≈190px), 나머지 1,300px 는 빈 캔버스.
표 3열 폭이 51/31/95px 로 붕괴(행 높이 64px, 열 구분선 `x=112..113`·`144..145`).

### 1.2 상세 화면 — 셀 오버플로

`table.slint` 셀 `Rectangle` 에 `clip` 이 없어, 좁아진 열에서 span 행이 셀 경계를 넘어
칠해졌다. 실측: 표 우측 테두리 `x=240..241` 인데 잉크는 `x=267` 까지(26px 초과),
셀 텍스트가 열 구분선을 관통 → "수직 구분선이 텍스트 영역을 관통" 증상.

### 1.3 래핑 예산이 창 폭과 무관

`wrap.rs` 의 예산은 문자 셀 80 고정(한글 2셀 → 40자). 픽셀 폭을 보지 않아 256px 열에서도
≈640px 짜리 행이 배치되고 `PGMLSpanRun` 이 `clip: false` 라 이웃 행·구분선 위로 칠해졌다.

### 1.4 렌더 충실도 5건 (파이프라인 덤프로 재현)

| # | 증상 | 원인 |
|---|------|------|
| 1 | 각주 참조·본문 소실 | `split_inline_by_lines` 의 "줄 끝 공백 스팬 제거" 루프가 `text=""` + `FootnoteRef` 스팬을 삭제 |
| 2 | HEX 색 검정/누락 | `ColorVal::Hex("#087F68")` 에 `#` 를 한 번 더 붙여 `##087F68` (UI·HTML 공용) |
| 3 | 3자리 HEX·CMYK 미표시 | `parse_color_to_slint` 가 `len()==7` 만 처리, `cmyk()` 분기 없음, `is_valid_html_color` 는 CMYK 거부 |
| 4 | 코드 블록 첫 줄 `[python]` | `render_code_block` 이 언어 라벨을 `code_content` 첫 줄에 삽입 |
| 5 | H4~H6 위계 소실 | 헤더 크기 사다리가 h1~h3 만 정의, 나머지 본문 크기 |

### 1.5 행 높이 계약 불일치

가상화 더미가 `행 수 × line-height` 만 썼는데 실제 행 높이는 `max(28px, preferred-height)`.
1행짜리 줄에서 7px 씩 어긋나 `viewport-height` 가 스크롤 중에 변한다.

### 1.6 차단 — 목록 화면 카드·미리보기

이 워크스페이스의 UI 컴포넌트 인벤토리(`EditorCanvas`·`Sidebar`·`RecentRow` 등 16개)에
카드 그리드/미리보기 축소(scale) 렌더러가 없다. `git status` 에도 UI 파일 변경이 없어
소스 없이 원인을 확정할 수 없다(스크린샷 A 는 표가 1:1 축소 없이 폭 1,548px 로 그려짐).

## 2. 수정 후 변경 사항

| 파일 | 변경 |
|---|---|
| `ui/editor.slint` | `content-width = min(content-max-width, flickable.width - 16)` 를 먼저 파생 → 거터는 `(width - content-width)/2`, 레이아웃은 `width: parent.width` + 좌우 패딩만(이중 차감 제거). 헤더 크기/줄높이를 `Theme.header-*()` 함수로 단일화. 가상화 더미에 `row-height-min` 반영. `content-width` 를 out 속성으로 노출 + `changed` → `canvas-width-changed` |
| `ui/theme.slint` | `font-size-h4/h5/h6`, `line-height-h4/h5/h6` 토큰 추가. `header-font-size()`·`header-line-height()` 사다리 함수(레벨 0 = 본문) |
| `ui/components/table.slint` | 셀 `Rectangle` 에 `clip: true` — 오버플로가 이웃 열·구분선에 닿지 못한다 |
| `src/wrap.rs` | `CELL_WIDTH_PX`·`INDENT_STEP_PX` 추가, `wrap_budget_for_width(indent, width_px)` 신설(상한 80 유지 → 넓은 창 회귀 0, 하한은 ADR 가독 최소 폭) |
| `src/editor_adapter.rs` | `document_to_line_model_with_width()` 신설(기존 API 는 위임). `parse_color_to_slint`: 3자리 HEX(니블 복제), `cmyk()`→`rgb()`, CSS 명명색 30종 확장 |
| `src/handlers/mod.rs` | `content_width_px` 상태 + `handle_canvas_width_changed`(8px 임계값으로 재렌더 억제) + `on_canvas_width_changed` 등록 |
| `src/ui_renderer.rs` | 서식/각주가 실린 스팬을 줄바꿈 마커로 오인해 자르지 않는다. `color_val_to_string`: HEX 이중 `#` 제거, CMYK→`rgb()` |
| `src/html_renderer.rs` | `color_val_to_css`: HEX 이중 `#` 제거, CMYK→`rgb()` (공용 `cmyk_to_rgb` 사용) |
| `pgml/src/span.rs` · `renderer.rs` | 공용 `cmyk_to_rgb()` 추가·재export (UI·HTML 변환식 단일 출처) |
| `src/ui/code.rs` | `code_content` 에 언어 라벨을 넣지 않는다 |

### 계약 테스트

| 파일 | 추가/변경 |
|---|---|
| `tests/layout_contract_test.rs` | 거터 공식을 `(flickable.width - root.content-width)/2` 로 갱신, `content-width` 파생식 고정, **이중 차감 회귀 방지 테스트 신설** |
| `tests/render_fidelity_test.rs` (신규) | 각주 마커 보존, HEX 6자리/3자리 이중 접두 금지, CMYK→rgb, 코드 블록 언어 라벨 분리 |
| `src/wrap.rs` 단위 | `wrap_budget_for_width` — 넓은 열 상한 유지 / 좁은 열 비례 감소 / 깊이 보정 / 하한 |
| `src/editor_adapter.rs` 단위 | 3자리 HEX·CMYK·명명색 해석 |

## 3. 수정 후 검증 결과

- `cargo test --workspace`: **전체 통과**(실패 0). 신규 5건 + 계약 1건 포함.
- `Mola_mola.pgml` 파이프라인 재덤프(`.local_data/verify_mola.txt`):

| 확인 항목 | 수정 전 | 수정 후 |
|---|---|---|
| 4행 각주 마커 | 없음 | `fn=Some(1)` |
| 47행 각주 마커 | 없음 | `fn=Some(2)` |
| 9행 색 | `##087F68` | `#087F68` (＋`blue`) |
| 119행 색 | `##61449A` | `#61449A` |
| 123행 색 | `##175` | `#175` |
| 124행 색 | `cmyk(0%,75%,90%,20%)` | `rgb(204,51,20)` |
| 96행 코드 첫 줄 | `[python]` | `routes = [("도심길", 42, 6, 58), …]` |
| HTML `##` 포함 | true | **false** |
| HTML `cmyk(` 포함 | true | **false** |
| HTML `color:#087F68` | 없음 | 있음 |

3자리 HEX·CMYK 는 Slint 색 해석 단위 테스트로도 고정(`#175` → (17,119,85),
`cmyk(0%,75%,90%,20%)` → (204,51,20)).

## 4. 후속 트랙 결과 (R3 · R1 완료 / R2 차단)

계획·결정 기록: [`plans/remaining_work_plan.md`](remaining_work_plan.md)

### R3 — 명명색 표 단일화 (완료)

- `pgml::span::named_color()` 신설(30종, 값은 CSS 명명색). `pgml::renderer` 로 재export.
- `editor_adapter`(자체 30종 표) · `pdf_renderer`(자체 9종 표) 가 공용 표를 쓰도록 교체 →
  **세 경로(UI·PDF·HTML)가 같은 이름에 같은 RGB** 를 낸다.
- `docs/LANGUAGE_SPEC.md` §2.6.1 에 지원 명명색 표·미지원 폴백·`green` 기준 명시.
- 검증: [`tests/named_color_consistency_test.rs`](../pgml_editor/tests/named_color_consistency_test.rs) 5건
  (CSS 값 일치·UI 경로 해석·미지원 폴백·HTML 위임·자체 표 부활 방지) 통과.

### R1 — 각주 본문 인라인 표시 (D1=A, 완료)

- `UIRenderer::attach_footnote_bodies()` — 각주 참조 스팬 **뒤에** 본문 스팬 부착.
  마커 스팬은 `text=""`(기존 파서 계약 유지), 본문 스팬은 `text=" "+본문` + 같은 `footnote` 값.
  `clean_text == 스팬 텍스트 연결` 불변식 유지.
- 표시 계층([`PGMLSpanRun`](../pgml_editor/ui/editor.slint) · [`PGMLTable`](../pgml_editor/ui/components/table.slint))이
  `text` 유무로 마커(`[n]` 상단첨자)와 본문(작은 글씨·보조 색)을 구분 — `SpanData` 필드 추가 없음.
- 스펙·ADR 정합: `LANGUAGE_SPEC §1.8.1`(편집기 표시 규칙), `sprint5_decision_record.md §2.1`
  (`footnote` 이중 의미 개정).
- `ui/misc.rs::render_footnote_block` 은 도달 불가임을 문서화(삭제 대신 B안 전환 재료로 보존).
- 실문서 검증(`Mola_mola.pgml`): 4행 → `fn=Some(1)` 마커 + "차량 이름을 빌려 만든 가상 기록이다…",
  47행 → `fn=Some(2)` 마커 + "[반올림] 여기서 계산하는 값은…", 두 줄 모두 `spans_concat_match=true`.
- 검증: [`tests/render_fidelity_test.rs`](../pgml_editor/tests/render_fidelity_test.rs) 8건 통과.

### R2 — 목록 화면 카드·미리보기 (차단 유지)

- 이 워크스페이스에 해당 화면 소스가 없어 착수 불가. 결정은 **D2=b(경량 미리보기 렌더러)** 로
  확정했고, 소스 확보 후 `PreviewRenderer` 신설 + 카드 레이아웃 규칙(`clip: true`, 절대 좌표 금지,
  `spacing` 토큰, 행 수 상한)으로 진행한다.
- `EditorCanvas` + `scale-factor` 안으로 전환할 경우, 래핑 예산에 `content-width × scale` 을
  전달하는 계약 확장이 함께 필요하다(현재 배율 1 고정).

### 남은 관찰 사항

- `green` 표시가 CSS 기준 `(0,128,0)` 으로 통일되어 기존 문서에서 종전보다 어둡게 보인다
  (HTML·PDF 와 일치된 정상 동작).
- 각주가 긴 문서는 인라인 본문 때문에 행 수가 늘어난다. 실제로 읽기 흐름을 해치면 "각주 접기"
  토글 또는 문서 끝 섹션(B안) 전환을 재검토한다.
