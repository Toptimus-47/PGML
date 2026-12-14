# PGML Editor 개선 계획안 (제안서 재검증 기반)

> **목적:** [`PGML_Editor_Development_Suggestions.md`](../PGML_Editor_Development_Suggestions.md)의 지적을 현재 로컬 코드와 전수 대조하고, 증거 등급과 우선순위를 재산정하여 실행 가능한 계획으로 확정한다.
>
> **상태:** **부분 착수 가능.** WS1과 결정 비종속 항목 10건은 즉시 착수할 수 있다. D1~D6은 각 작업에만 종속되므로 해당 시점에 확정하면 된다(5.0절 의존성 표).
>
> **기준:** 제안서가 참조한 원격 커밋 `505db5198e28f87f8c7688f1306a1c036bfafffc`는 **역사적 참고 자료**로만 사용했다. 모든 판정은 현재 로컬 작업 트리를 직접 읽어 내린 것이다.

---

## 1. 검토 방법과 기준선

### 1.1 기준선 상태

| 항목 | 확인 값 |
|---|---|
| 브랜치 | `main` → `PGML/main` 추적 |
| 작업 트리 | **미커밋 변경 33건 이상** (`[`.gitignore`](../.gitignore)`, [`docs/API.md`](../docs/API.md), [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md), [`docs/LANGUAGE_SPEC.md`](../docs/LANGUAGE_SPEC.md), [`kanban.md`](../kanban.md) 등) |
| 워크스페이스 | `pgml` + `pgml_editor` 2-크레이트, edition 2024 |
| 테스트 배치 | [`pgml_editor/tests/`](../pgml_editor/tests) 아래 2파일 + `fixtures/` 4개 |

작업 트리가 더럽다는 사실이 **모든 작업의 제약 조건**이다. 구현 시 기존 변경을 보존하고, 충돌 시 덮어쓰지 않고 대안을 제시한다.

### 1.2 검증 방식

정적 판독만으로 판정하지 않고, 각 지적마다 **호출 경로와 데이터 흐름을 끝까지 추적**했다. 특히 다음 구분을 엄격히 적용했다.

- **원본 손실**과 **표시 오류**를 구분한다. `raw_lines`가 SSOT이므로 렌더링 손실은 원본 손실이 아니다.
- **도달 가능한 결함**과 **도달 불가한 죽은 코드**를 구분한다.
- **의미 보존 변경**과 **정보 손실 변경**을 구분한다.

### 1.3 증거 등급 정의

| 등급 | 의미 |
|---|---|
| `Confirmed` | 현재 코드에서 호출 경로와 결과가 소스로 확정됨 |
| `Partial` | 지적의 일부만 성립. 심각도 조정 필요 |
| `Stale` | 현재 코드와 불일치. 이미 해결되었거나 존재하지 않음 |

---

## 2. 제안서 항목 재검증 결과

| # | 제안서 지적 | 현재 코드 근거 | 등급 |
|---|---|---|---|
| 1 | 저장 시 원본 경로 대신 파일명 사용 | [`handle_save()`](../pgml_editor/src/handlers/file.rs:72)가 `ui.get_file_name()`에 기록. 이 값은 [file.rs:46](../pgml_editor/src/handlers/file.rs:46), [file.rs:104](../pgml_editor/src/handlers/file.rs:104)에서 **basename만** 설정됨 | **Confirmed** |
| 2 | 본문 내 `//`가 주석으로 해석 | 렉서가 [lexer/mod.rs:295](../pgml/src/lexer/mod.rs:295)에서 `//`를 만나면 텍스트 수집 중단, [lexer/mod.rs:206](../pgml/src/lexer/mod.rs:206)이 줄 끝까지 `Comment`로 소비 | **Confirmed** |
| 3 | 빈 표 셀 누락 | [`finish_cell()`](../pgml/src/parser/block.rs:112)이 빈 셀을 push하지 않고, [`normalize_table_rows()`](../pgml/src/parser/block.rs:203)가 **말미**에 패딩 → `A\t\tC`가 `A,C,빈칸`으로 열 밀림 | **Confirmed** |
| 4 | 표 삭제가 종료 태그 별칭 누락 | [`handle_table_delete()`](../pgml_editor/src/handlers/table.rs:145)가 `[/TBL]`만 탐색. `[/TL]`/`[/TB]` 문서에서는 여는 줄 **1줄만** 삭제되고 본문·닫는 태그가 고아로 잔존 | **Confirmed** |
| 5 | 파싱 오류 시 빈 AST로 대체 | 빈 AST 대체는 사실이나 [`render_with_raw_lines()`](../pgml_editor/src/ui_renderer.rs:38)가 raw 라인을 1:1 재매핑하므로 **원문 텍스트는 보존**, 오류는 토스트 노출 ([handlers/mod.rs:62](../pgml_editor/src/handlers/mod.rs:62)) | **Partial** |
| 6 | 선택 영역 앵커 미동기화 | `active-selection-anchor`는 [editor.slint:837](../pgml_editor/ui/editor.slint:837)에 선언만 되고 TextInput 선택 변경 시 갱신되지 않음. 커서만 [editor.slint:536](../pgml_editor/ui/editor.slint:536)에서 동기화 | **Confirmed** |
| 7 | 코드 블록 라인 카운트 가정 | [`code_raw_line_count()`](../pgml_editor/src/ui/code.rs:9)가 항상 `1` 반환 | **Confirmed** |
| 8 | 표 뷰모델의 수동 문법 해석 | [`to_pgml_markup()`](../pgml_editor/src/table_editor.rs:79)이 항상 `[TBL]`로 정규화, 셀 내 `\t`를 4칸 공백 치환, 이스케이프 없음 | **Confirmed** |
| 9 | `idx * 32` 가상 행 높이 | [editor.slint:488](../pgml_editor/ui/editor.slint:488) `estimated-y: idx * 32` + [editor.slint:661](../pgml_editor/ui/editor.slint:661) 고정 32px 더미 | **Confirmed** |
| 10 | 설정을 실행 디렉터리에 저장 | [`PREFS_FILE`](../pgml_editor/src/config.rs:23)이 CWD 상대 `.local_data/.preferences` | **Confirmed** (규칙 정합성은 D2 참조) |
| 11 | `pdf_exporter.rs`가 원본 마크업 출력 | 해당 파일 **부재**. 이미 [`pdf_renderer.rs`](../pgml_editor/src/pdf_renderer.rs) 단일 AST 경로로 통합 ([file.rs:137](../pgml_editor/src/handlers/file.rs:137)) | **Stale** |
| 12 | `tests/tests/` 중첩 경로로 테스트 미발견 | 중첩 경로 없음. `tests/` 정상 배치 | **Stale** |

**결론:** 12건 중 9건 성립, 1건 부분 성립, 2건 무효. 제안서의 심각도 서열은 그대로 승계할 수 없다.

---

## 3. 제안서에 없는 신규 발견

| # | 발견 | 근거 | 위험 |
|---|---|---|---|
| N1 | `table_handler.rs`가 렉서가 해석 불가한 문법 생성 | [`handle_title_edited()`](../pgml_editor/src/table_handler.rs:39)가 `[TL {title}]` 공백 형식 출력. 렉서 표 인식은 `TL(`/`TL:`/`TL;`만 지원 ([lexer/mod.rs:343](../pgml/src/lexer/mod.rs:343)) | 호출 시 표가 `SpanOpen`으로 오파싱되어 **표 소실** |
| N2 | 표 관련 문법이 3중 구현 | [`lexer`](../pgml/src/lexer/mod.rs:343) / [`table_editor`](../pgml_editor/src/table_editor.rs:10) / [`table_handler`](../pgml_editor/src/table_handler.rs:1) 이 각자 태그·구분자를 해석 | 규칙 불일치가 구조적으로 재발 |
| N3 | 시작 문서와 파일 열기의 개행 규칙 불일치 | [main.rs:32](../pgml_editor/src/main.rs:32)는 `.lines()`로 후행 빈 줄 제거, [file.rs:53](../pgml_editor/src/handlers/file.rs:53)은 `split('\n')`로 보존 | 시작 문서 저장 시 후행 개행 유실 |
| N4 | 이탤릭 표시가 유니코드 수학 문자로 치환 | [`to_unicode_italic()`](../pgml_editor/src/editor_adapter.rs:153) | 편집은 안전(TextInput이 `raw-text` 사용, [editor.slint:534](../pgml_editor/ui/editor.slint:534)) 하나 복사·검색 결과 오염 |
| N5 | 미지원 색상명이 검정으로 무음 폴백 | [`parse_color_to_slint()`](../pgml_editor/src/editor_adapter.rs:197) | 사용자 색상 지정이 조용히 무시됨 |
| N6 | 설정 손상 시 무음 덮어쓰기 | [`load_preferences()`](../pgml_editor/src/config.rs:72)가 파싱 실패 시 즉시 기본값 저장, 모든 I/O 오류 `let _ =` | 설정 복구 불가 |
| N7 | 도달 불가 코드 3종이 컴파일 대상 | `table_handler::` 호출 0건, [`legacy_renderer`](../pgml_editor/src/legacy_renderer.rs)는 자체 테스트에서만 참조, [`editor_handlers`](../pgml_editor/src/editor_handlers.rs)는 re-export shim | N1이 다시 연결되면 즉시 손상 |
| N8 | raw-line 매칭이 시작 라인 정확 일치에 의존 | [ui_renderer.rs:70](../pgml_editor/src/ui_renderer.rs:70) `positions[bi].start_line == current_1based` | 블록 카운트 오차 시 해당 블록이 통째로 미렌더링 |

---

## 4. 우선순위 평가

### 4.1 평가 축

제안서 원안의 P0~P4는 위험 종류만 나열해 실행 순서를 정해주지 못한다. 다음 5축으로 재평가했다.

| 축 | 정의 |
|---|---|
| 손실 등급 | `S1` 무음 원본 손실 · `S2` 가시적 원본 변조 · `S3` 산출물/표시 손실 |
| 도달 빈도 | 주 사용 흐름에서 발생하는가 |
| 탐지 가능성 | 사용자가 손실을 알아챌 수 있는가 |
| 수정 비용 | 변경 범위와 회귀 위험 |
| 선행성 | 다른 수정의 전제인가 |

최상위 조건은 `S1 + 빈도 상 + 탐지 불가`다. 원본이 보존되고 화면에 즉시 보이는 결함은 등급을 내린다.

### 4.2 등급 조정 내역

원안 대비 **2건 하향, 1건 상향, 1건 대폭 하향**했다. 근거를 남긴다.

- **빈 표 셀 P0 → P1 하향.** [`from_raw_lines()`](../pgml_editor/src/table_editor.rs:51)의 `line.split('\t')`는 **중간 빈 문자열을 보존**한다. 따라서 셀 편집 round-trip이 빈 셀을 파괴하지 않는다. 손상은 "표시 열 밀림 + 값이 다른 열에 기록될 위험"으로 한정되므로 무음 원본 파괴가 아니다.
- **렉서 `//` P0 → P1 하향.** `raw_lines`가 SSOT이므로 원본 파일은 안전하다. 손실 범위는 AST를 경유하는 PDF/HTML/Markdown **내보내기 산출물**이다.
- **선택 앵커 P1 → P1 상단 상향.** 원본 마크업을 잘못 변조하며, 주 사용 흐름(텍스트 선택 후 서식)에서 발생한다.
- **`table_handler` 신규 결함 P0 후보 제외.** 호출 지점 0건으로 현재 도달 불가. 위생 작업으로 이관하되 제거는 서두른다.

### 4.3 최종 순위

| 순위 | 항목 | 손실 | 빈도 | 탐지 | 비용 | 등급 |
|---|---|---|---|---|---|---|
| 1 | 저장이 basename에 기록 | **S1** | 상 | **불가** | 저 | **P0** |
| 2 | 표 삭제가 `[/TBL]`만 인식 | **S1** | 중 | **불가** | 저 | **P0** |
| 3 | 선택 앵커 미동기화로 서식이 줄 시작부터 적용 | S2 | 상 | 가시 | 중 | **P1** |
| 4 | 렉서가 본문 `//`를 주석으로 소비 | S3 | 상 | 가시 | 저 | **P1** |
| 5 | 표 직렬화가 `[TBL]`로 재작성·`\t` 치환 | S2 | 상 | **불가** | 중 | **P1** |
| 6 | 빈 표 셀 누락 후 말미 패딩 | S2 | 중 | 가시 | 중 | **P1** |
| 7 | 코드 블록이 항상 1라인으로 계산 | S3 | 상 | 가시 | **고** | **P1** |
| 8 | raw-line 매칭이 정확 일치 의존 | S3 | 상 | 가시 | 중 | **P1** |
| 9 | 위험한 죽은 코드 3종 제거 | — | 0 | — | 저 | **P2** |
| 10 | 시작 문서 개행 규칙 불일치 | S1(미세) | 하 | 불가 | 저 | **P2** |
| 11 | 설정 CWD 상대 경로 + 오류 무음 처리 | S1(설정만) | 하 | 불가 | 중 | **P2** |
| 12 | `idx * 32` 가상 행 높이 | S3 | 상 | 가시 | 중 | **P2** |
| 13 | 이탤릭 유니코드 치환 / 색상 검정 폴백 | S3 | 상 | 가시 | 저 | **P3** |

### 4.4 1순위 선정 근거

세 조건이 겹치기 때문이다.

1. 파일을 열면 [file.rs:46](../pgml_editor/src/handlers/file.rs:46)에서 basename만 저장된다.
2. 저장 시 [file.rs:79](../pgml_editor/src/handlers/file.rs:79)이 `Saved: {파일명}` 토스트로 **성공을 알린다.**
3. 원본은 갱신되지 않고 실행 디렉터리에 새 파일이 생긴다.

사용자는 저장이 성공했다고 믿고 편집기를 닫고, 이후 원본을 열면 작업이 사라져 있다. [`.gitignore`](../.gitignore:49)에 `Untitled.pgml`이 등록되어 있는 것은 이 경로가 이미 관찰되었음을 시사한다.

반면 수정 비용은 낮다. [`file-name`](../pgml_editor/ui/editor.slint:857)은 TopBar 표시 전용 단일 속성이며 전체 경로 속성이 없으므로, Rust 측에 경로 필드를 추가하는 것만으로 해결된다. **저비용 고위험이라 최우선**이다.

### 4.5 순위를 뒤집을 수 있는 조건

정직하게 남긴다. 다음이 확인되면 등급이 바뀐다.

- `[TL]`/`[TB]` 별칭 문서가 실제 자산에 없다면 2번은 P2로 하향.
- GUI에서 선택 후 서식이 정상 동작한다면 3번은 철회. 현재는 갱신 지점이 [edit.rs:128](../pgml_editor/src/handlers/edit.rs:128) 등 **사후 덮어쓰기뿐**임을 근거로 유지한다.
- 다중 행 코드 블록에서 `[/CD]`가 화면에 노출되지 않는다면 7번은 오판이다.

### 4.6 기술 가정 재검증 — 순위에 미치는 영향

WS2·WS3·WS4의 설계는 세 가지 기술 가정에 의존했다. 재검증 결과 **한 건은 가정이 거짓, 한 건은 부분 성립, 한 건은 미확인**이다. 설계를 아래와 같이 교체했다.

| 가정 | 재검증 결과 | 조치 |
|---|---|---|
| 백틱 이스케이프로 표 셀 구분자까지 보호할 수 있다 | **부분 성립.** 대괄호는 보호되나 구분자는 보호되지 않는다. 게다가 현행 4칸 공백 치환은 오히려 **새 구분자를 만든다** | WS2-c 설계 교체, **D5 신설** |
| `SourceSpan`에 `end_line`이 없어 AST만으로 블록 라인 수를 알 수 없다 | **거짓.** `end_line`은 이미 존재하고 `span_from`이 채우고 있다. 다만 블록 타입별 의미 불일치와 후행 개행 시 +1 오차가 있다 | **D4 재정의** |
| Slint에서 선택 시작점을 읽을 수 있는지 | **미확인.** 선택을 *설정하는* API는 이미 사용 중임을 확인. *읽는* API는 확인 필요 | WS4-a 3안 분기, **U1 신설** |

---

## 5. 실행 묶음

개별 항목보다 **같은 코드 영역을 공유하는 묶음 단위**로 처리해 회귀 위험을 줄인다.

### 5.0 선행 조건과 착수 가능 범위

**WS1은 D1~D6 어느 것에도 의존하지 않는다.** 따라서 결정을 기다리지 않고 즉시 착수한다. 결정 항목은 특정 작업에만 종속되며, 그 작업에 도달했을 때 확정하면 된다.

| 결정·확인 | 종속 대상 | 비종속 시 대체 |
|---|---|---|
| D1 표 태그 별칭 정책 | WS2-c에만 | WS2-a/b는 별칭 판정만 공용화하면 진행 가능 |
| D2 설정 파일 위치 | WS5-3에만 | 다른 WS5 항목은 무관 |
| D3 `//` 주석 규칙 범위 | WS3-a에만 | WS3-b는 무관 |
| D4 `SourceSpan` 의미 확정 | WS4-b에만 | WS3-b 방어는 D4 없이 가능 |
| D5 셀 구분자 이스케이프 정책 | WS2-c에만 | WS2-a/b는 무관 |
| D6 디자인 명칭·토큰 단일화 | WS7 문서화에만 | 토큰 자체는 현재 값으로 진행 |
| U1 Slint 선택 읽기 API | WS4-a 구현 방식 | 확정 전까지 WS4-a는 설계만 |

**결정 없이 착수 가능한 항목 10건:** Git 기준선, WS1 3건, WS2-a 2건, WS2-b 2건, WS3-b, WS5-1, WS5-2.

```mermaid
flowchart TD
    WS1[WS1 문서 경로와 저장: 결정 불필요]
    WS1 --> WS2a[WS2-a 표 삭제 범위]
    WS1 --> WS2b[WS2-b 빈 표 셀]
    WS1 --> WS3b[WS3-b 라인 매칭 방어]
    WS1 --> WS51[WS5-1 죽은 코드 제거]
    WS1 --> WS52[WS5-2 개행 규칙 통일]
    WS2a --> WS2c[WS2-c 표 직렬화 SSOT]
    WS2b --> WS2c
    D1[결정 D1 태그 별칭] --> WS2c
    D5[결정 D5 셀 구분자 정책] --> WS2c
    WS3b --> WS3a[WS3-a 주석 규칙]
    D3[결정 D3 주석 규칙 범위] --> WS3a
    WS3b --> WS4b[WS4-b 코드 블록 라인 매핑]
    D4[결정 D4 span 의미 확정] --> WS4b
    WS4b --> WS4a[WS4-a 선택 앵커]
    U1[확인 U1 Slint 선택 읽기 API] --> WS4a
    WS51 --> WS6[WS6 표시 정밀도]
    WS6 --> WS7[WS7 UX 설계와 검증]
    WS4a --> WS7
    WS52 --> WS7
```

- **WS1** = 1번. 모든 작업의 전제. 저장이 틀리면 어떤 수정도 검증할 수 없다.
- **WS2** = 2·5·6번. 표 문법 삼분이 공통 원인이므로 한 번에 통일한다.
- **WS3** = 4·8번. 둘 다 "원문 라인 ↔ AST 대응" 문제다.
- **WS4** = 3·7번. 회귀 위험이 가장 큰 영역.
- **WS7** = 제품 정체성에 기반한 UX 설계와 검증. WS6의 행 높이 교체 이후에 착수한다.

---

### WS1 — 문서 경로와 저장

**증상**
다른 디렉터리의 파일을 열고 편집 후 저장하면 원본이 갱신되지 않고 실행 디렉터리에 동명 파일이 생성된다.

**근거 위치**
[`handle_open_file()`](../pgml_editor/src/handlers/file.rs:32), [`handle_save()`](../pgml_editor/src/handlers/file.rs:72), [`handle_save_as()`](../pgml_editor/src/handlers/file.rs:90), [`confirm_save_if_dirty()`](../pgml_editor/src/handlers/mod.rs:123)

**재현 테스트 (수정 전 작성)**
1. 임시 디렉터리에 `a.pgml`을 만들고 현재 CWD와 다른 경로임을 보장한다.
2. 열기 → 한 줄 편집 → 저장.
3. 검증: 원본 `a.pgml` 내용이 갱신되었는가. CWD에 `a.pgml`이 생성되지 않았는가.
4. 현재 코드에서 두 검증 모두 실패해야 한다.

**수정 설계**
- [`EditorHandlers`](../pgml_editor/src/handlers/mod.rs:23)에 `document_path: Rc<RefCell<Option<PathBuf>>>`를 추가한다. Slint 속성은 추가하지 않는다. `file-name`은 표시 전용으로 유지한다.
- `handle_open_file`: `document_path = Some(path.clone())`, `file_name = basename`.
- `handle_save`: `document_path`가 `Some`이면 그 경로에 기록. `None`이면 `handle_save_as()`로 위임한다. **현재처럼 CWD에 쓰는 경로를 남기지 않는다.**
- `handle_save_as`: 선택 경로에 기록 후 `document_path`와 `file_name`을 함께 갱신.
- 원자적 저장: 같은 디렉터리에 임시 파일 작성 → 쓰기 완료 확인 → `rename`으로 교체. 실패 시 원본을 보존하고 오류 토스트를 띄운다.
- 저장 실패 시 `is_dirty`를 해제하지 않는다(현재 코드는 성공 분기에서만 해제하므로 이 부분은 유지).

**완료 조건**
- 재현 테스트 통과.
- 신규 문서 저장 시 Save가 `Save As` 대화상자로 유도된다.
- 저장 실패를 강제했을 때(읽기 전용 디렉터리) 원본이 그대로 남고 dirty가 유지된다.

**회귀 위험**
낮음. 변경이 [`handlers/file.rs`](../pgml_editor/src/handlers/file.rs)와 [`handlers/mod.rs`](../pgml_editor/src/handlers/mod.rs)에 국한된다.

---

### WS2 — 표 정합성

세 항목이 동일한 문법 해석 결함을 공유한다.

#### WS2-a. 표 삭제 범위

**증상**
`[/TL]`/`[/TB]`로 닫힌 표를 삭제하면 여는 줄만 지워지고 본문과 닫는 태그가 남는다.

**수정 설계**
- [`handle_table_delete()`](../pgml_editor/src/handlers/table.rs:139)의 종료 태그 판정을 `[/TBL]`/`[/TL]`/`[/TB]` 3종으로 확장한다.
- **닫는 태그를 찾지 못하면 삭제를 중단**하고 오류 토스트를 띄운다. 현재는 `end_idx = line_idx`로 남아 1줄만 지운다.
- 동일 판정 로직이 [`apply_to_raw_lines()`](../pgml_editor/src/table_editor.rs:114)에 중복되어 있으므로 공용 함수로 추출한다.

**재현 테스트**
세 별칭 각각에 대해 표 앞뒤에 문장을 배치하고, 삭제 후 앞뒤 문장만 남는지 검증한다.

#### WS2-b. 빈 표 셀

**증상**
`A\t\tC`가 3열 표에서 `A`, `C`, 빈칸 순으로 표시된다. 사용자가 2번째 열을 편집하면 값이 3번째 열에 들어간다.

**수정 설계**
- [`finish_cell()`](../pgml/src/parser/block.rs:112)의 `if !current_cell_inlines.is_empty()` 조건을 제거하고, 셀 경계에 도달하면 **빈 셀도 push**한다.
- 행 시작/종료 판정을 명시적으로 분리한다. 행에 아무 셀도 시작되지 않은 상태에서 개행을 만나면 셀을 만들지 않는다(빈 줄 보존).
- `normalize_table_rows`의 말미 패딩은 **행이 실제로 짧은 경우에만** 유효하다. `A\tB`는 2셀 행이고 3열 표에서 말미 패딩이 맞다. 반면 `A\t\tC`는 3셀 행이므로 패딩 없이 위치가 보존되어야 한다. 이 구분이 이 수정의 핵심이다.

**재현 테스트**
`A\t\tC`, `\tB\t`, `A\t\t`, 한글 포함 표 각각에서 셀 개수와 각 셀 인덱스를 검증한다.

#### WS2-c. 직렬화 SSOT

**증상**
셀을 한 번만 편집해도 `[TL]...[/TL]`이 `[TBL]...[/TBL]`로 재작성되고, 셀 내부 탭이 4칸 공백으로 치환된다.

**가정 재검증 — 백틱 이스케이프는 구분자를 보호하지 못한다**

| 대상 | 검증 결과 |
|---|---|
| 백틱 이스케이프의 존재 | 명세 [LANGUAGE_SPEC.md:140-145](../docs/LANGUAGE_SPEC.md:140)에 정의. 렉서 [lexer/mod.rs:232](../pgml/src/lexer/mod.rs:232) 및 텍스트 수집 루프 [lexer/mod.rs:278-289](../pgml/src/lexer/mod.rs:278)에 구현 |
| `[` 보호 | **성립.** `` `[ ``는 렉서가 다음 문자를 리터럴로 흡수해 `Text("[")`로 방출하고, 파서가 [block.rs:179](../pgml/src/parser/block.rs:179)에서 그대로 셀 내용에 넣는다 |
| `\t` 보호 | **불성립.** 이스케이프 해제가 **렉서**에서 일어나고, 셀 분리는 **파서**가 이미 해제된 문자열에 대해 수행한다([block.rs:146-147](../pgml/src/parser/block.rs:146)). 즉 백틱으로 감싸도 파서는 구분자로 본다 |
| 현행 4칸 공백 치환 | **모순.** [to_pgml_markup()](../pgml_editor/src/table_editor.rs:90)이 탭을 4칸 공백으로 바꾸는데, 파서는 4칸 공백도 구분자로 인식한다. 탭을 가진 셀은 치환 후 **열이 오히려 늘어난다** |

**수정 설계 — D5 결정 선행**
- 태그 별칭을 뷰모델에 보존한다(D1 결정 사항). 원본 여는 태그 문자열을 기억하고 직렬화 시 그대로 출력한다.
- 대괄호는 **백틱 이스케이프로 처리 가능**하므로 직렬화 시 `[`와 백틱 앞에 백틱을 삽입한다.
- 셀 구분자는 백틱으로 해결할 수 없으므로 세 갈래 중 하나를 택한다(D5).
  - (b) **단기 권장.** 셀 내용에 구분자 금지를 명문화하고, 직렬화 시 구분자가 발견되면 **조용히 변형하지 않고 사용자에게 오류를 표시**한다. 무음 정보 손실을 금지하는 원칙과 일치한다.
  - (a) **중기.** 렉서가 이스케이프 문자를 `Token::Escaped`로 **분리 방출**하도록 변경한다(텍스트 버퍼 flush + 대기 토큰 큐). 파서가 리터럴 탭과 구분자를 구별할 수 있게 된다.
  - (c) 셀 전용 이스케이프를 명세에 추가한다. 명세 변경이 필요하다.
- `parse(serialize(t))`의 구조 동등성을 검증하는 속성 테스트를 추가한다.

**완료 조건**
- 세 하위 항목의 재현 테스트가 모두 통과.
- 표를 편집하지 않고 저장했을 때 원본 바이트가 변하지 않는다.

---

### WS3 — 렉서 충실도와 라인 매칭

#### WS3-a. 본문 내 `//`

**증상**
`https://example.org/a`가 `https:`만 남고 나머지가 사라진다. Markdown/HTML/PDF 내보내기에서 URL 뒷부분이 소실된다.

**수정 설계**
- [lexer/mod.rs:295](../pgml/src/lexer/mod.rs:295)의 `//` 텍스트 수집 중단을 제거한다.
- [lexer/mod.rs:206](../pgml/src/lexer/mod.rs:206)의 주석 판정을 **줄 시작(선행 공백 허용)에서만** 성립하도록 좁힌다. 이는 D3 결정 사항이다.
- 코드 블록 내부는 별도 경로([lexer/mod.rs:123](../pgml/src/lexer/mod.rs:123))이므로 영향이 없다.

**재현 테스트**
`https://example.org/a`, 줄 시작 `// 주석`, 문장 중간 `//`, 코드 블록 내 `//` 네 경우를 구분해 검증한다. 기존 `test_horizontal_rules`가 `not rule [HRZ]` 텍스트를 기대하므로 함께 회귀 확인한다.

#### WS3-b. raw-line 매칭 방어

**증상**
블록의 실제 점유 라인 수가 계산값보다 크면, 이후 블록의 시작 라인이 이미 지나간 상태가 되어 해당 블록이 통째로 렌더링되지 않는다.

**수정 설계**
- [ui_renderer.rs:70](../pgml_editor/src/ui_renderer.rs:70)의 정확 일치 비교를 **전진 건너뛰기**로 교체한다. 시작 라인이 현재 위치보다 과거인 블록은 소비하고 넘어가되, 진단 정보를 남긴다.
- 카운트 계산이 틀렸을 때 조용히 사라지는 대신 최소한 원문 라인을 빈 라인으로 보존한다.

**완료 조건**
카운트를 의도적으로 틀리게 만든 테스트에서 이후 블록이 여전히 렌더링된다.

---

### WS4 — 편집 상태

#### WS4-a. 선택 앵커

**증상**
텍스트를 선택하고 Bold를 누르면 선택 구간이 아니라 **줄 시작부터 커서까지**가 감싸진다.

**근거**
[`apply_tag()`](../pgml_editor/src/handlers/edit.rs:97)가 `active_selection_anchor`를 읽지만, 이 값은 초기값 `0`에서 선택 조작으로 갱신되지 않는다. 설정 지점은 [edit.rs:128](../pgml_editor/src/handlers/edit.rs:128), [edit.rs:160](../pgml_editor/src/handlers/edit.rs:160), [edit.rs:182](../pgml_editor/src/handlers/edit.rs:182)의 사후 덮어쓰기뿐이다.

**가정 재검증 — 선택 설정은 확인, 선택 읽기는 미확인**

| 확인 항목 | 결과 |
|---|---|
| Slint 버전 | 1.17.1 ([pgml_editor/Cargo.toml:11](../pgml_editor/Cargo.toml:11)) |
| 선택을 *설정*하는 API | **존재 확인.** [editor.slint:552](../pgml_editor/ui/editor.slint:552)에서 `set-selection-offsets(start, end)`를 이미 호출 중 |
| 선택 시작점을 *읽는* API | **미확인 (U1).** 현재 코드는 `cursor-position-byte-offset`만 읽는다 ([editor.slint:536](../pgml_editor/ui/editor.slint:536)) |

**U1 확인 절차 — WS4-a 착수의 첫 단계**
Slint 내장 `TextInput` 정의에서 읽기 가능한 선택 속성을 확인한다.
```
find / -name builtins.slint -path "*slint-1.17.1*" 2>/dev/null
```
해당 파일의 `TextInput`에 `selection-start`/`selection-end`/`anchor` 계열 속성이 있으면 (A)안, 없으면 (B)/(C)안으로 확정한다.

**수정 설계 — 3안 분기**
- (A) 읽기 API가 있으면 `active-selection-anchor`에 결선한다. 비용 최소.
- (B) 없으면 Slint 내부에서 앵커를 추적한다. `key-pressed`의 shift 수정자와 `cursor-position-byte-offset` 변화로 유지할 수 있으나 **마우스 드래그 선택을 추적할 수 없어 불완전**하다.
- (C) 없고 (B)도 감당이 어려우면 선택 래핑을 포기하고 **커서 삽입만** 수행하며, 선택 영역 서식은 미지원임을 사용자에게 알린다.

**어느 안이든 `apply_tag`는 앵커 신뢰성을 먼저 검증해야 한다.** 범위 초과, 문자 경계 위반, 다른 줄 참조 중 하나라도 걸리면 (C) 동작으로 폴백하여 **줄 시작부터 감싸는 현재 결함을 재발시키지 않는다.**

**재현 테스트**
`hello world`에서 `world`를 선택하고 Bold 적용 시 `hello [B]world[/TC]`가 되어야 한다. 현재 코드는 `[B]hello world[/TC]`를 만든다.

#### WS4-b. 코드 블록 라인 매핑

**증상**
다중 행 `[CD]` 블록의 첫 줄만 코드 패널로 렌더링되고 나머지 줄은 일반 텍스트로 노출되며 `[/CD]` 태그가 화면에 보인다.

**근거**
[`code_raw_line_count()`](../pgml_editor/src/ui/code.rs:9)가 `1`을 반환하고 [`render_code_block()`](../pgml_editor/src/ui/code.rs:14)이 `1`개 라인만 생성한다. 인접 블록에 미치는 영향은 WS3-b가 방어한다.

**가정 재검증 — `SourceSpan`은 이미 `end_line`을 가진다**

앞선 계획안은 "`span_from`이 `start_line`만 채운다"고 전제했으나 **이는 거짓이었다.**

| 확인 항목 | 실제 코드 |
|---|---|
| 필드 존재 | `SourceSpan { start_line, start_col, end_line, end_col }` ([pgml/src/ast.rs:67-72](../pgml/src/ast.rs:67)) |
| 채움 여부 | [`span_from()`](../pgml/src/parser/mod.rs:92)이 `end_line: self.line_no`로 채운다 |
| 문제 | 필드가 없는 것이 아니라 **의미가 블록 타입별로 불일치**한다 |

**실제 결함 — 호출 시점 불일치**
- 코드 블록은 [`consume_optional_newline()`](../pgml/src/parser/block.rs:84) **후에** `span_from`을 호출한다. 이때 `line_no`는 이미 다음 줄로 전진해 있어, **후행 개행이 있으면 `end_line`이 실제보다 1 크다**.
- 표도 같은 순서다([block.rs:197-198](../pgml/src/parser/block.rs:197)).
- 제목은 개행 소비 **전에** 호출하므로 `end_line`이 시작 줄에 머무른다.

즉 `end_line`은 존재하지만 **"포함 범위"와 "다음 줄"이 뒤섞여 있어** 그대로 라인 수 계산에 쓰면 블록마다 1라인씩 어긋난다.

**수정 설계 — D4 재정의**
D4는 "필드를 추가한다"가 아니라 **"`end_line`을 포함(inclusive) 의미로 확정하고 `span_from` 호출 시점을 통일한다"** 이다.
- 모든 블록에서 `consume_optional_newline()` **이전**에 `span_from`을 호출하도록 순서를 통일한다.
- `end_line`은 해당 블록이 점유한 **마지막 라인**으로 계약을 명시하고 [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md)에 기록한다.
- 그 다음 [`code_raw_line_count()`](../pgml_editor/src/ui/code.rs:9)를 `end_line - start_line + 1`로 계산한다. **오차가 있으므로 재현 테스트로 먼저 확정한 뒤 사용한다.**

**렌더러 매핑 규칙**
코드 블록은 `[CD]` 1줄 + 코드 N줄 + `[/CD]` 1줄 = N+2 라인이다. 오프셋 0은 `is_code_start`, 1..=N은 `is_code_content`, 마지막은 빈 라인으로 매핑해 닫는 태그가 화면에 노출되지 않게 한다.

**완료 조건**
5행 코드 블록에서 raw 라인 7개와 렌더 라인 7개가 1:1 대응하고, `[/CD]`가 화면에 나타나지 않으며, 이후 블록이 모두 렌더링된다.

---

### WS5 — 위생과 영속화

- **죽은 코드 제거.** `table_handler::` 호출 0건, [`legacy_renderer`](../pgml_editor/src/legacy_renderer.rs)는 자체 테스트에서만 참조, [`editor_handlers`](../pgml_editor/src/editor_handlers.rs)는 shim이다. 셋 다 제거하고 [`lib.rs`](../pgml_editor/src/lib.rs:30) 선언을 정리한다. **N1의 손상 경로를 물리적으로 제거하는 것이 목적**이므로 단순 정리가 아니다.
- **개행 규칙 통일.** [main.rs:32](../pgml_editor/src/main.rs:32)의 `.lines()`를 [file.rs:53](../pgml_editor/src/handlers/file.rs:53)과 같은 `split('\n')`로 맞춘다.
- **설정 영속화.** D2 결정에 따라 저장 위치를 정한 뒤, 손상 파일 무음 덮어쓰기를 제거하고 I/O 오류를 사용자에게 표시한다.

---

### WS6 — 표시 정밀도

- **가상 행 높이.** [editor.slint:488](../pgml_editor/ui/editor.slint:488)의 `idx * 32` 추정은 제목·표·코드 블록의 실제 높이와 어긋나 스크롤 점프를 만든다. 누적 높이 테이블 또는 Slint 레이아웃 기반 가시성 판정으로 교체하고, 교체 전후 스크롤 동작을 측정으로 비교한다.
- **표시 전용 변환 명시.** [`to_unicode_italic()`](../pgml_editor/src/editor_adapter.rs:153)과 [`parse_color_to_slint()`](../pgml_editor/src/editor_adapter.rs:197)의 폴백은 표시 전용임을 코드에 명시하고, 복사 결과 오염 여부를 확인한다.

---

### WS7 — 제품 정체성 기반 UX 설계와 검증

앞선 WS1~WS6은 **결함 제거**다. WS7은 그 위에서 "이 편집기가 무엇인지"를 화면으로 일관되게 구현하고 측정하는 작업이다.

**제품 정체성 정의**
노트 중심의 Seamless Hybrid Editing. 라인 단위로 활성 라인만 `TextInput`으로 열리고([editor.slint:533](../pgml_editor/ui/editor.slint:533)), 비활성 라인은 span 렌더([`PGMLRichLine`](../pgml_editor/ui/editor.slint:53))로 표시된다. 최종 기준은 "예쁜 화면"이 아니라 **"작성한 노트를 안전하고 편안하게 다룰 수 있는 편집기"** 다.

**확인된 디자인 자산**

| 자산 | 값 | 위치 |
|---|---|---|
| 캔버스 | Pastel Sky Blue `#d6e6f5` | [theme.slint:4](../pgml_editor/ui/theme.slint:4) |
| 서피스 | 자연광 `#f9faf4` | [theme.slint:5](../pgml_editor/ui/theme.slint:5) |
| 액센트 | Calm Green `#426745` / `#a3cca3` | [theme.slint:23-25](../pgml_editor/ui/theme.slint:23) |
| 본문·제목 | 16px / 30·25·20px | [theme.slint:50-53](../pgml_editor/ui/theme.slint:50) |
| 모노 | 14px | [theme.slint:54](../pgml_editor/ui/theme.slint:54) |
| 간격 | 4 / 8 / 16 / 24 / 32 | [theme.slint:57-61](../pgml_editor/ui/theme.slint:57) |
| 레이아웃 | 툴바 64, 사이드바 256, 줄번호 48, 상태바 40 | [theme.slint:74-77](../pgml_editor/ui/theme.slint:74) |

**코드로 확인된 UX 결함 9건**

| # | 결함 | 근거 |
|---|---|---|
| X1 | 편집 진입 시 레이아웃 변화. `TextInput`에 `wrap` 미지정, 프리뷰는 span 가로 배치 | [editor.slint:533-546](../pgml_editor/ui/editor.slint:533) 대 [editor.slint:53-89](../pgml_editor/ui/editor.slint:53) |
| X2 | Slint가 `font-italic`을 지원하는데도 이탤릭을 유니코드 수학 문자로 치환 | [editor_adapter.rs:153](../pgml_editor/src/editor_adapter.rs:153) 대 [editor.slint:71](../pgml_editor/ui/editor.slint:71) |
| X3 | 밑줄·취소선을 고정 오프셋 사각형으로 그림. 글자 크기 변화에 어긋남 | [editor.slint:75-87](../pgml_editor/ui/editor.slint:75) |
| X4 | 서식 닫기가 항상 `[/TC]`라 부분 해제 불가. 명세의 `[/B]` 부분 해제와 불일치 | [handlers/mod.rs:176-185](../pgml_editor/src/handlers/mod.rs:176), [LANGUAGE_SPEC.md:137](../docs/LANGUAGE_SPEC.md:137) |
| X5 | 툴바에 Bold·Italic·Underline만 존재. 취소선·강조·색상·제목·목록·인용·코드의 UI 진입점 없음 | [handlers/mod.rs:174-185](../pgml_editor/src/handlers/mod.rs:174) |
| X6 | 가상 행 높이 32px 고정 | [editor.slint:488](../pgml_editor/ui/editor.slint:488) |
| X7 | 포커스 링·선택 상태 토큰 부재. `shadow-color-focused`만 존재 | [theme.slint:46](../pgml_editor/ui/theme.slint:46) |
| X8 | 사이드바 256px 고정, 툴바 접기 없음 | [theme.slint:75](../pgml_editor/ui/theme.slint:75), [editor.slint:903](../pgml_editor/ui/editor.slint:903) |
| X9 | 상태바 40px 토큰만 있고 표시 정보 정의 없음 | [theme.slint:77](../pgml_editor/ui/theme.slint:77) |

**설계 목표 5축**

- **UX1 편집 연속성.** 활성·비활성 라인 전환 시 세로 레이아웃이 변하지 않는다. 폰트 크기·줄 높이·wrap 정책을 동일 토큰에서 파생시킨다.
- **UX2 타이포 위계 정합.** 토큰만 사용한다. 이탤릭은 `font-italic`을 직접 쓰고, 장식선은 폰트 메트릭에서 파생한다.
- **UX3 서식 도달성.** 명세가 지원하는 요소 전부에 UI 진입점을 만든다. 닫기는 속성별 태그(`[/B]` 등)를 사용한다.
- **UX4 캔버스 우선.** 사이드바·툴바를 접을 수 있게 하고, 본문 최대 폭과 상태바 정보를 설계한다.
- **UX5 접근성.** 포커스 링 토큰을 신설하고 대비 기준을 만족시키며 키보드 전용 경로를 보장한다.

> 식별자 규칙: `U1`은 Slint 선택 읽기 API **확인 항목**(6절)을 가리키고, WS7의 설계 축은 `UX1`~`UX5`로 구분한다.

**검증 계획 — 측정이 기준값보다 선행**

| 검증 | 방법 | 합격 기준 |
|---|---|---|
| 레이아웃 불변 | 활성 라인을 100회 전환하며 스크롤 오프셋과 행 높이 델타 기록 | 델타 0 |
| 타이포 일치 | 동일 라인의 `TextInput` preferred-height 대 `PGMLRichLine` preferred-height | 차이 0~1px |
| 시각 회귀 | 1280x800, 1440x900, 200% DPI × 상태 6종: 빈 문서, 제목+본문, 표 편집 중, 코드 블록, 긴 줄, 파싱 오류 | 의도치 않은 잘림·겹침·점프 없음 |
| 대비 | WCAG AA. 본문 4.5:1, 대형 3:1 | 미달 토큰을 목록화하고 교체 |
| 서식 도달성 | 명세 요소별 UI 조작 경로 체크리스트 | 도달 가능 100% |
| 한글 IME | 조합 중 커서·선택·서식 적용 | 조합 중 깨짐 없음 |

Golden Image는 **회귀 탐지용으로만** 사용한다. 픽셀 유사도를 미적 우수성의 지표로 삼지 않는다.

**선행 조건**
WS6의 행 높이 교체가 선행되어야 X1·X6 검증이 의미를 가진다. D6이 확정되지 않아도 토큰 값은 현재 것을 사용해 착수할 수 있다.

---

## 6. 결정 필요 사항

**결정 6건(D1~D6)과 확인 1건(U1)** 이다. 5.0절대로 모두 착수를 막지는 않으며, 각 작업에 도달했을 때 확정하면 된다. 권장안을 함께 적는다.

### D1 — 표 태그 별칭 정책

| 옵션 | 득 | 실 |
|---|---|---|
| **(권장) 원본 별칭 보존** | "사용자가 쓴 노트를 변형하지 않는다" 원칙과 일치. git diff가 조용해짐 | 뷰모델에 태그 문자열 보관 필요 |
| `[TBL]`로 정규화 | 직렬화 단순, 문법 일원화 | 표를 편집만 해도 문서가 변경됨. 사용자 자산 무단 변형 |

권장: **별칭 보존.** 편집은 사용자가 요청한 셀 내용에만 작용해야 한다.

### D2 — 설정 파일 저장 위치

| 옵션 | 득 | 실 |
|---|---|---|
| (A) 현행 `.local_data` 유지 | 워크스페이스 격리 규칙과 정합. 저장소 내 자기완결 | CWD 상대라 실행 위치가 바뀌면 설정 분실. 앱 배포 시 부적절 |
| **(권장) OS 사용자 설정 경로** | 실행 위치 독립. 배포 가능. 표준 관례 | `.local_data` 격리 규칙과 충돌하므로 **규칙 예외를 명시해야 함** |

`/Documents`·`.local_data` 격리 규칙은 개발 워크스페이스 산출물을 다루는 규칙이다. 사용자 응용프로그램의 **설정**은 사용자 자산이므로 별도 경로가 맞다. 다만 규칙 충돌을 인지하고 결정해야 한다.

### D3 — `//` 주석 규칙

| 옵션 | 득 | 실 |
|---|---|---|
| **(권장) 줄 시작에서만 주석** | URL·코드 조각 보존. 명세 서술과 일치 | 문장 끝 주석 불가 |
| 줄 시작 + 공백 뒤 `//` | 인라인 주석 가능 | `https://`와 구분 불가하여 URL이 다시 깨질 위험 |

권장: **줄 시작 전용.**

### D4 — `SourceSpan` 의미 확정 (가정 정정 반영)

`end_line`은 **이미 존재하고 채워지고 있다**([pgml/src/ast.rs:67](../pgml/src/ast.rs:67), [parser/mod.rs:92](../pgml/src/parser/mod.rs:92)). 문제는 필드 부재가 아니라 **호출 시점 불일치로 인한 의미 혼재**다.

| 옵션 | 득 | 실 |
|---|---|---|
| **(권장) `end_line`을 포함 의미로 확정 + `span_from` 호출 시점 통일** | 이후 모든 라인 계산이 정확해진다. 렌더러·내보내기 공통 이득 | 파서 전반 수정, 기존 라인 관련 테스트 영향 |
| `block_raw_line_count`에 raw_lines 전달 | 국소적 | 호출부 확산, 근본 원인 미해결 |

권장: **(A).** WS4-b와 WS3-b의 취약성이 같은 뿌리에서 나온다. 단 `end_line`의 실제 값이 기대와 일치하는지 **재현 테스트로 먼저 확인한 뒤** 계산식에 사용한다.

### D5 — 표 셀 구분자 이스케이프 정책

백틱 이스케이프는 대괄호는 보호하지만 **셀 구분자는 보호하지 못한다**(렉서에서 해제가 끝나고 파서가 구분자를 찾기 때문, [block.rs:146](../pgml/src/parser/block.rs:146)).

| 옵션 | 득 | 실 |
|---|---|---|
| **(권장) 단기: 셀 안 구분자 금지 + 직렬화 시 오류 표시** | 무음 변형이 없다. 비용 최소. 원칙과 일치 | 탭을 포함한 셀을 표현할 수 없다 |
| 중기: 렉서가 이스케이프를 `Token::Escaped`로 분리 방출 | 근본 해결. 리터럴 탭과 구분자를 구별 | 토큰 파이프라인 변경, 회귀 위험 |
| 셀 전용 이스케이프를 명세에 추가 | 표현력 최대 | 명세·파서·직렬화 동시 변경 |

권장: **단기 (금지 + 오류 표시)로 막고, 중기 과제로 (a)를 등록.** 어떤 경우에도 현행 4칸 공백 치환([table_editor.rs:90](../pgml_editor/src/table_editor.rs:90))은 제거한다 — 파서가 4칸 공백도 구분자로 읽으므로 열이 늘어난다.

### D6 — 디자인 명칭과 참조 문서 정리

[theme.slint:1](../pgml_editor/ui/theme.slint:1)은 **"Ethereal Editor"** 를, 제안서는 **"Biophilic Minimalism"** 을 가리킨다. 색·간격 팔레트는 양쪽을 모두 지지하지만 명칭이 이원화되어 있다. 또한 `theme.slint`가 참조하는 **`DESIGN.md`가 저장소에 존재하지 않는다.**

| 옵션 | 득 | 실 |
|---|---|---|
| **(권장) 하나로 통일하고 나머지를 별칭으로 기록** + `DESIGN.md` 신설 | 문서 일관성, 토큰 근거 확보 | 명칭 선택이 필요 |
| 두 이름을 계층으로 분리(내부/외부) | 마케팅과 내부 구현 구분 | 표현 혼선 지속 |

권장: **명칭을 하나로 확정**하고 토큰 근거 문서를 만든다.

### U1 — Slint 선택 읽기 API 확인 (결정이 아닌 확인 항목)

| 확인 방법 | 판정 |
|---|---|
| `find / -name builtins.slint -path "*slint-1.17.1*" 2>/dev/null` 후 `TextInput`의 선택 계열 속성 확인 | 있으면 (A)안, 없으면 (B)/(C)안 |

선택을 **설정**하는 `set-selection-offsets`는 이미 사용 중이다([editor.slint:552](../pgml_editor/ui/editor.slint:552)). **읽는** API만 미확인이다.

---

## 7. 검증 전략과 합격 기준

| 수준 | 필수 체크 | 합격 기준 |
|---|---|---|
| 원문 무결성 | 열기→저장→재열기, 반복 편집, 표 편집 후 미편집 바이트 비교 | 의도하지 않은 바이트·구조 변화 없음 |
| 표 정합성 | 빈 셀, 별칭 3종, 셀 내 구분자·대괄호 | `parse(serialize(t))` 구조 동등 |
| 편집 상태 | 선택 후 서식, 다중 행 코드 블록, 커서 복원 | 입력 위치·선택이 예측 가능하게 유지 |
| 내보내기 | URL·한글·표 포함 문서의 PDF/HTML/Markdown | 원문 텍스트가 산출물에 모두 존재 |
| 레이아웃 불변 | 활성 라인 전환 시 스크롤 오프셋·행 높이 델타 | 델타 0 |
| 시각 회귀 | 3개 해상도·DPI × 상태 6종 스크린샷 | 잘림·겹침·점프 없음 |
| 접근성 | WCAG AA 대비, 포커스 링, 키보드 경로 | 미달 0건, 전 조작 키보드 도달 |
| 정적 검사 | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` | 경고 0 |
| 전체 테스트 | `cargo test --workspace` | 전부 통과 |

각 항목은 **수정 전 재현 테스트를 먼저 작성**하고, 실패를 확인한 뒤 수정한다. 수정 후 재현 테스트와 전체 테스트를 함께 통과시킨다.

---

## 8. 남은 위험과 미검증 항목

- GUI를 실행해 육안 검증하지 않았다. **화면 동작을 확인했다고 주장하지 않는다.** 4.5절의 조건들은 GUI 확인으로만 확정된다.
- Slint 1.17.1의 `TextInput`이 선택 시작점을 **읽는** API를 노출하는지 미확인이다(U1). 이에 따라 WS4-a는 (A)/(B)/(C) 세 갈래로 열려 있다.
- 백틱 이스케이프로 셀 구분자를 보호할 수 없다는 점이 확인되었다. D5의 중기안(렉서 토큰 분리)은 토큰 파이프라인 변경을 수반하므로 회귀 위험이 있다.
- `theme.slint`가 참조하는 `DESIGN.md`가 저장소에 없다. WS7의 토큰 근거가 코드 주석에만 의존한다.
- Golden Image 기준 이미지가 아직 없다. WS7의 시각 회귀는 **기준 이미지를 새로 만드는 것부터** 시작해야 하며, 초기 기준이 결함을 포함할 수 있다.
- 성능 기준선(1천/1만/10만 줄 지연시간)은 측정하지 않았다. WS6·WS7 이후 측정이 필요하다.
- 작업 트리가 더러운 상태이며, 어떤 변경이 사용자 소유인지 커밋 이력으로 구분하지 않았다. 첫 작업에서 diff를 검토한다.
- `[TL]`/`[TB]` 별칭을 쓰는 실제 사용자 문서의 존재 여부가 미확인이다.
- 성능 기준선(1천/1만/10만 줄 지연시간)은 측정하지 않았다. WS6 이후 측정이 필요하다.
- 작업 트리가 더러운 상태이며, 어떤 변경이 사용자 소유인지 커밋 이력으로 구분하지 않았다. 첫 작업에서 diff를 검토한다.

---

## 9. 작업 금지 사항

- 승인 없이 `git reset --hard`, `git clean -fd`, 강제 푸시, `git pull`, rebase, 브랜치 전환, stash 생성·적용, 커밋·푸시를 수행하지 않는다.
- 기존 사용자 변경을 덮어쓰지 않는다. 충돌 시 파일과 대안을 제시한다.
- 파일 전체를 교체하지 않는다. 최소 범위 diff만 적용한다.
- GUI를 검증하지 못한 상태에서 완료를 선언하지 않는다.

---

## 10. 실행 체크리스트

| # | 작업 | 묶음 |
|---|---|---|
| 1 | Git 기준선 기록 및 기존 변경 보존 범위 확인 | WS1 |
| 2 | 저장 경로 재현 테스트 작성 | WS1 |
| 3 | `document_path` 분리 및 원자적 저장 | WS1 |
| 4 | 표 삭제 별칭 재현 테스트 | WS2 |
| 5 | 표 삭제 3별칭 인식 및 미발견 시 중단 | WS2 |
| 6 | 빈 표 셀 재현 테스트 | WS2 |
| 7 | 셀 경계 빈 셀 보존 및 정규화 재설계 | WS2 |
| 8 | 표 직렬화 별칭 보존·대괄호 이스케이프·구분자 정책(D5)·round-trip 테스트 | WS2 |
| 9 | `//` 렉서 재현 테스트 | WS3 |
| 10 | 줄 시작 전용 주석 규칙 적용 | WS3 |
| 11 | raw-line 매칭 전진 건너뛰기 방어 | WS3 |
| 12 | 선택 서식 재현 테스트 | WS4 |
| 13 | U1 확인 후 선택 앵커 결선 및 폴백 방어 | WS4 |
| 14 | 코드 블록 라인 매핑 재현 테스트 | WS4 |
| 15 | span 의미 확정(D4) 후 라인 카운트 정확화 | WS4 |
| 16 | 죽은 코드 3종 제거 및 clippy 0 | WS5 |
| 17 | 시작 문서 개행 규칙 통일 | WS5 |
| 18 | 설정 영속화 강화 (D2 확정 후) | WS5 |
| 19 | 가상 행 높이 교체 및 측정 | WS6 |
| 20 | 표시 전용 변환 명시 | WS6 |
| 21 | 편집·프리뷰 타이포·줄 높이·wrap 정합 (UX1·UX2) | WS7 |
| 22 | 서식 진입점 확충 및 속성별 닫기 태그 적용 (UX3) | WS7 |
| 23 | 사이드바·툴바 접기, 본문 폭, 상태바 정보 설계 (UX4) | WS7 |
| 24 | 포커스 링 토큰 신설 및 대비 측정 (UX5) | WS7 |
| 25 | 레이아웃 불변·타이포 일치 측정 | WS7 |
| 26 | Golden Image 기준 생성 및 3해상도 회귀 베이스라인 | WS7 |
| 27 | 최종 정적 검사·전체 테스트·GUI 수동 검수 | 전체 |

### 10.1 실행 상태 (실측 — 항목 6~13)

> 판정은 코드·테스트 직접 대조 결과다. 게이트: `cargo build --workspace` 성공 · `cargo test --workspace` **385 passed / 0 failed** · `cargo clippy --workspace --all-targets -- -D warnings` 경고 0.

| # | 작업 | 상태 | 근거 |
|:--:|---|:--:|---|
| 6 | 빈 표 셀 재현 테스트 | ✅ | `test_table_empty_cell_positions_preserved` · `test_table_leading_and_trailing_empty_cells` ([`pgml/src/parser/mod.rs:238`](../pgml/src/parser/mod.rs:238)) |
| 7 | 셀 경계 빈 셀 보존·정규화 | ✅ | `finish_cell` 가드 + 구분자별 push ([`pgml/src/parser/block.rs:121`](../pgml/src/parser/block.rs:121)) |
| 8 | 표 직렬화 별칭·이스케이프·D5·round-trip | ✅ | Sprint 7 `S7-2a/2b/2c` 선행 흡수 ([`pgml/src/serialize/table.rs`](../pgml/src/serialize/table.rs:1)) |
| 9 | `//` 렉서 재현 테스트 | ✅ | `test_comment_only_at_line_start_and_url_preserved` ([`pgml/src/lexer/mod.rs:785`](../pgml/src/lexer/mod.rs:785)) |
| 10 | 줄 시작 전용 주석 규칙 | ✅ | `at_line_start` 가드 ([`pgml/src/lexer/mod.rs:245`](../pgml/src/lexer/mod.rs:245)) |
| 11 | raw-line 매칭 전진 건너뛰기 방어 | ✅ | `WS3-b` 과거 블록 소비 루프 ([`pgml_editor/src/ui_renderer.rs:74`](../pgml_editor/src/ui_renderer.rs:74)) |
| 12 | 선택 서식 재현 테스트 | ✅ | `handlers::edit::tests` 3건 + 표면 계약 [`selection_anchor_is_wired_from_text_input_to_rust_handler`](../pgml_editor/tests/slint_smoke_test.rs:145) |
| 13 | 선택 앵커 결선(U1) | ✅ (코드) | U1 해소 실측: Slint 1.17.1 `TextInput.anchor_position_byte_offset`(`i-slint-core-1.17.1/items/text.rs:750`). `EditorCanvas.active-selection-anchor` 신설 + `TextInput` 결선 + `MainWindow` `<=>` 전파 + 라인 전환 리셋 |

| 19 | 가상 행 높이 교체 | ✅ (코드) | 픽셀 추정(`idx * 32`)·고정 28/32px 더미 제거 → 행 인덱스 창(`window-first/last` = 행 높이 상한/하한 파생, 상위집합 보장) + `virtualize-min-lines`(2000) 이하 무가상화. 자리표시자 높이는 `Theme.line-height-*` 토큰 × 래핑 행 수. 표면 계약 테스트 2건 신설([`slint_smoke_test.rs`](../pgml_editor/tests/slint_smoke_test.rs)) |
| 20 | 표시 전용 변환 명시 | ✅ | [`parse_color_to_slint()`](../pgml_editor/src/editor_adapter.rs:156) 폴백이 표시 전용임을 명시 + 복사 오염 경로 없음 확인(원문은 `raw-text`). `to_unicode_italic()` 은 `S4-2`/`WS6-2` 에서 이미 제거 |
| 24 | UX5 접근성 — 포커스 링 토큰·대비 측정 | ✅ (코드) | `Theme.focus-ring-{color,width,offset}` 신설([`theme.slint`](../pgml_editor/ui/theme.slint:48) — `#426745`·2px·2px). 적용 **4지점**(검색 `find-input`·치환 `replace-input`·표 셀 `cell-input`·표 제목 `title-input`) — 모두 **기존 wrapper 의 border 만 조건부**로 켜 레이아웃 불변(중첩 Rectangle 0). 신설 [`theme_contrast_test.rs`](../pgml_editor/tests/theme_contrast_test.rs) 4건: 텍스트 12쌍 4.5:1 · UI·링 6쌍 3:1(실측 focus-ring surface 6.14 · canvas 5.06) · 링 두께 하한 2px · 4개 입력의 `has-focus` 결선 실재. 게이트 **414 passed / clippy 0** |

**미검증(완료 선언 아님):** ① 실제 창에서 드래그 선택 후 `[B]`/`[I]` 를 적용했을 때 **선택 구간만** 감싸지는지 ② 스크롤 점프가 실제로 사라졌는지 ③ 가상화 임계 초과 문서의 체감 성능 — 모두 육안/측정 대상이므로 `S4-8` 수동 검증으로 승계한다(`F4`, `D-S8-5` GUI 하네스 미도입).

**잔여(이번 미착수):** 14~18번은 Sprint 6/6F/7 이 선행 흡수(`code_raw_line_count` 재귀화 · XDG 설정 경로 · 원자적 쓰기). **21~23·25·26번**(UX1~UX4 · Golden Image)과 `S6F-B` 는 백로그로 유지한다. `pgml-refactor-5-3`(lexer 모듈 분리)은 완료됐고, **24번은 `WS7-24` 로 완료**(위 표).

**보드 등록·커밋 경계 정합 (2026-12-11):** 잔여 21~23·25·26번은 실행 보드 `.ai/kanban.md`(로컬 전용)의 `[To Do]` 카드로 **전량 등록**되어 원장과 범위가 일치한다(이슈 2 해소). `WS7-24` 산출물의 **미커밋 상태**는 원장 `CMT` 절의 2커밋(`CMT-1a` 코드 / `CMT-1b` 문서)으로 해소한다(이슈 1). 커밋 대상 문서에서 git-ignored 경로(`Documents/`·`.ai/`)를 클릭 링크로 쓰지 않는 **경로 위생 규칙**은 원장 운영 규칙 5에 신설했다(이슈 3).
**완료로 이동:** 19·20번(WS6 표시 정밀도)과 Phase 6 FormatFlags(ADR-003)는 2026-12-10 완료 — 계약은 [`plans/adr003_formatflags_decision_record.md`](adr003_formatflags_decision_record.md), 게이트 397 passed / clippy 0.
