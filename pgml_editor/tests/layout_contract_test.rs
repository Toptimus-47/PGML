//! 레이아웃 표면 계약 — WS7-23 (UX4 캔버스 우선 / 결함 `X8`·`X9`).
//!
//! # 이 테스트가 고정하는 것
//!
//! "캔버스 우선"은 **취향이 아니라 계약**이다. GUI 하네스가 없으므로(`D-S8-5`) 다음 세 가지를
//! 표면 원문에서 확인한다:
//!
//! 1. 본문 최대 폭 토큰이 존재하고, 본문 배치가 **그 토큰에서** 여백을 파생한다
//!    (값을 상수로 되돌리면 넓은 창에서 줄 길이가 다시 무너진다).
//! 2. 사이드바 접기/펼치기가 **키보드로 도달 가능**하다(마우스 전용이면 키보드 사용자는 캔버스를
//!    넓힐 수 없다).
//! 3. 상태바가 위치·전체 줄·인코딩·언어를 **실제로 표시**한다(`X9` — 토큰만 있고 정보 정의가
//!    없던 상태의 회귀 방지).
//!
//! # 정직 기록
//!
//! 이 테스트는 **원문 계약**만 검사한다. 창을 띄워 실제 픽셀 폭·접힘 애니메이션을 재는 것은
//! `S4-8` 수동 검증 소관이다.

const THEME_SLINT: &str = include_str!("../ui/theme.slint");
const EDITOR_SLINT: &str = include_str!("../ui/editor.slint");

/// 본문 최대 폭 토큰이 존재하고, 본문 배치가 토큰에서 여백을 파생해야 한다.
#[test]
fn content_max_width_token_drives_body_gutter() {
    assert!(
        THEME_SLINT.contains("content-max-width"),
        "Theme 에 본문 최대 폭 토큰(content-max-width)이 없다 — 캔버스 우선(UX4) 계약 위반"
    );
    assert!(
        EDITOR_SLINT.contains("Theme.content-max-width"),
        "본문 배치가 Theme.content-max-width 를 참조하지 않는다 — 상수로 되돌리면 넓은 창에서 줄 길이가 무너진다"
    );
    // 여백은 "남는 폭의 절반"이어야 한다 — 좌우 대칭이 아니면 본문이 한쪽으로 붙는다.
    assert!(
        EDITOR_SLINT.contains("content-gutter"),
        "본문 여백 파생값(content-gutter)이 사라졌다 — 클램프가 무력화된다"
    );
    // Why 기준이 content-width 인가: 여백은 "남는 폭의 절반"이되, 남는 폭은 먼저 확정된
    //   본문 폭(content-width)에서 파생해야 한다. 종전에는 최대 폭 토큰을 직접 빼고 그 거터를
    //   레이아웃 폭에서 또 빼서(W − 4g) 창이 넓을수록 본문이 좁아졌다(1920px 창에서 0px).
    assert!(
        EDITOR_SLINT.contains("(flickable.width - root.content-width) / 2"),
        "본문 여백이 (뷰포트 폭 − 본문 폭) / 2 로 파생되지 않는다 — 좌우 대칭 클램프가 아니다"
    );
    assert!(
        EDITOR_SLINT.contains(
            "min(Theme.content-max-width, max(0px, flickable.width - Theme.space-sm * 2))"
        ),
        "본문 폭이 (최대 폭, 뷰포트 − 좌우 여백) 의 최솟값으로 확정되지 않는다"
    );
}

/// 거터 이중 차감 회귀 방지 — 레이아웃 폭에서 거터를 **다시** 빼면 안 된다.
///
/// Why 원문 검사인가: GUI 하네스가 없어 픽셀 폭을 잴 수 없지만, 이중 차감은 식 하나로
///   재발한다(수동 검증: 표가 190px 로 접혀 셀 텍스트가 열 구분선을 관통).
#[test]
fn content_gutter_is_not_subtracted_twice() {
    assert!(
        !EDITOR_SLINT.contains("width: parent.width - root.content-gutter * 2"),
        "본문 레이아웃 폭에서 거터를 다시 빼면 내용 폭이 W − 4g 로 붕괴한다(넓은 창일수록 좁아짐)"
    );
    // 거터는 패딩으로만 적용한다 — 폭 계산과 패딩이 같은 값을 두 번 소비하지 않는다.
    assert!(
        EDITOR_SLINT.contains("padding-left: root.content-gutter")
            && EDITOR_SLINT.contains("padding-right: root.content-gutter"),
        "거터가 좌우 패딩으로 적용되지 않는다 — 대칭 배치가 깨진다"
    );
}

/// 사이드바 접기/펼치기는 키보드로 도달 가능해야 한다 (`show-sidebar` 토글).
#[test]
fn sidebar_toggle_is_reachable_from_keyboard() {
    assert!(
        EDITOR_SLINT.contains("show-sidebar"),
        "show-sidebar 속성이 사라졌다 — 사이드바 접기 자체가 불가능해진다"
    );
    // 접힘 경로: 사이드바 닫기 요청.
    assert!(
        EDITOR_SLINT.contains("root.show-sidebar = false"),
        "사이드바를 접는 경로가 없다"
    );
    // 펼침/토글 경로: Ctrl+B 단축키.
    assert!(
        EDITOR_SLINT.contains("root.show-sidebar = !root.show-sidebar"),
        "키보드 토글 경로가 없다 — 마우스 전용이면 캔버스를 넓힐 수단이 없다 (UX4)"
    );
    assert!(
        EDITOR_SLINT.contains("event.modifiers.control && event.text == Key.B"),
        "사이드바 토글 단축키(Ctrl+B) 배선이 사라졌다"
    );
}

/// 서식 버튼 묶음은 접을 수 있어야 한다 (`X8` 툴바 축).
///
/// Why 로컬 상태인가: 접기는 표시 상태일 뿐이라 Rust 콜백을 신설하지 않는다 —
/// 등록 1:1 계약만 늘고 얻는 것이 없다(`slint_smoke_test` 무영향).
#[test]
fn format_button_group_collapses_without_new_callbacks() {
    assert!(
        EDITOR_SLINT.contains("format-collapsed"),
        "서식 묶음 접기 상태가 사라졌다 — 툴바 밀도를 낮출 수단이 없다 (UX4)"
    );
    assert!(
        EDITOR_SLINT.contains("if !root.format-collapsed : HorizontalLayout"),
        "서식 묶음이 조건부로 숨겨지지 않는다 — 접기 토글이 무동작이 된다"
    );
    assert!(
        EDITOR_SLINT.contains("toolbar-collapse"),
        "접기 토글 툴팁이 로케일 문자열을 쓰지 않는다 (i18n 단일 테이블 위반)"
    );
}

/// 상태바는 위치·전체 줄·인코딩·언어를 표시한다 (`X9` 회귀 방지).
#[test]
fn status_bar_exposes_position_and_document_facts() {
    for needle in [
        "status-line-prefix",
        "status-total-prefix",
        "status-table-prefix",
        "root.encoding",
        "root.lang",
    ] {
        assert!(
            EDITOR_SLINT.contains(needle),
            "상태바 표시 항목 '{needle}' 이 사라졌다 — X9(정보 정의 부재) 회귀"
        );
    }
    // 표 좌표계는 열/행 1-기반 표기여야 한다(좌표는 사람이 읽는 값).
    assert!(
        EDITOR_SLINT.contains("(root.table-col + 1)"),
        "표 좌표가 1-기반으로 표기되지 않는다"
    );
}
