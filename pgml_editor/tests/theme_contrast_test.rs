//! 토큰 대비 회귀 — WS7 실행 체크리스트 #24 (UX5 접근성 / 결함 X7).
//!
//! # 이 테스트가 고정하는 것
//!
//! "팔레트가 WCAG AA 를 만족한다"는 사실을 **주석이 아니라 측정**으로 유지한다. 색 토큰을
//! 손으로 고치면 대비가 조용히 무너지므로, 테스트 시점의 `theme.slint` 원문을 파싱해
//! 상대 휘도·대비비를 계산하고 기준 미달 시 실패한다. 정규식 크레이트를 dev-dependency 로
//! 늘리지 않기 위해 파서는 직접 구현한다(`i18n_sweep_test` 와 같은 방침).
//!
//! # 기준 (`plans/plan_suggested.md` WS7 검증 계획)
//!
//! - 본문 텍스트: 4.5:1 — WCAG 2.1 1.4.3(AA)
//! - 비텍스트 UI 요소·포커스 링: 3:1 — WCAG 2.1 1.4.11(AA)

use std::collections::BTreeMap;

/// 표면 정의 원문 — 파일이 정본이므로 include 로 스냅샷한다.
const THEME_SLINT: &str = include_str!("../ui/theme.slint");
const EDITOR_SLINT: &str = include_str!("../ui/editor.slint");
const TABLE_SLINT: &str = include_str!("../ui/components/table.slint");

/// 텍스트 대비 계약: (전경 토큰, 배경 토큰, 최소 대비비).
///
/// Why 4.5 인가: 본문 크기(16px) 텍스트의 AA 기준이다. 제목(h1 30px)만 3:1 이지만
/// 토큰 단위로는 더 엄격한 쪽을 적용해 두면 크기 조합이 바뀌어도 안전하다.
const TEXT_PAIRS: &[(&str, &str, f64)] = &[
    ("on-surface", "surface", 4.5),
    ("on-surface", "background", 4.5),
    ("on-surface", "surface-container-lowest", 4.5),
    ("on-surface", "surface-container", 4.5),
    ("on-surface-variant", "surface", 4.5),
    ("on-primary", "primary", 4.5),
    ("on-secondary", "secondary", 4.5),
    ("on-primary-container", "primary-container", 4.5),
    ("on-secondary-container", "secondary-container", 4.5),
    ("on-error", "error", 4.5),
    ("error", "surface", 4.5),
    ("inverse-on-surface", "inverse-surface", 4.5),
];

/// 비텍스트/포커스 링 계약: (요소 토큰, 인접 배경 토큰, 최소 대비비).
const UI_PAIRS: &[(&str, &str, f64)] = &[
    ("outline", "surface", 3.0),
    ("primary", "surface", 3.0),
    ("focus-ring-color", "surface", 3.0),
    ("focus-ring-color", "background", 3.0),
    ("focus-ring-color", "surface-container-lowest", 3.0),
    ("focus-ring-color", "surface-container", 3.0),
];

/// `out property <color> name: #rrggbb;` 만 수집한다.
///
/// Why rgba() 를 제외하나: 알파가 있는 토큰은 **합성 후** 색이 배경에 의존하므로
/// 단독 대비 계산이 성립하지 않는다. 불투명 토큰만 계약 대상으로 삼는다.
fn hex_color_tokens(source: &str) -> BTreeMap<String, (u8, u8, u8)> {
    let mut out = BTreeMap::new();
    for line in source.lines() {
        // Why trim 이 먼저인가: 선언은 `export global Theme {` 안쪽이라 4칸 들여쓰기를 가진다.
        // 주석만 벗기고 trim 하지 않으면 접두사 비교가 전 라인에서 실패한다(실측 실패 모드 2).
        let Some(rest) = strip_line_comment(line)
            .trim()
            .strip_prefix("out property <color> ")
        else {
            continue;
        };
        let Some((name, value)) = rest.split_once(':') else {
            continue;
        };
        let value = value.trim().trim_end_matches(';').trim();
        if let Some(rgb) = parse_hex(value) {
            out.insert(name.trim().to_string(), rgb);
        }
    }
    out
}

/// Why 주석을 먼저 잘라내나: 선언 라인은 `#d6e6f5;   // Pastel Sky Blue` 처럼 뒤에 설명이
/// 붙는다. 주석을 남긴 채 `;` 를 벗기면 값이 `#d6e6f5;   // …` 로 오염되어 파서가 전 토큰을
/// 놓친다(실측으로 확인된 실패 모드).
fn strip_line_comment(line: &str) -> &str {
    match line.find("//") {
        Some(at) => &line[..at],
        None => line,
    }
}

/// `#rrggbb` → (r, g, b). 3자리 축약형·rgba() 는 `None`.
fn parse_hex(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some((
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ))
}

/// `out property <length> name: 2px;` 의 수치(px) 를 뽑는다.
fn length_token(source: &str, name: &str) -> Option<f64> {
    let needle = format!("{name}:");
    source.lines().find_map(|line| {
        let rest = strip_line_comment(line)
            .trim()
            .strip_prefix("out property <length> ")?;
        let raw = rest.strip_prefix(&needle)?;
        let value = raw.trim().trim_end_matches(';').trim();
        value
            .strip_suffix("px")
            .unwrap_or(value)
            .trim()
            .parse()
            .ok()
    })
}

/// WCAG 2.1 상대 휘도에 쓰는 채널 선형화.
fn channel_luminance(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.039_28 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG 2.1 상대 휘도.
fn relative_luminance(rgb: (u8, u8, u8)) -> f64 {
    0.2126 * channel_luminance(rgb.0)
        + 0.7152 * channel_luminance(rgb.1)
        + 0.0722 * channel_luminance(rgb.2)
}

/// WCAG 2.1 대비비 (1.0 ~ 21.0).
fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// 토큰 쌍의 대비비 — 토큰 이름이 사라지면 그 사실을 이름으로 알린다.
fn ratio_of(tokens: &BTreeMap<String, (u8, u8, u8)>, fg: &str, bg: &str) -> f64 {
    let front = *tokens
        .get(fg)
        .unwrap_or_else(|| panic!("theme.slint 에 불투명 색 토큰 `{fg}` 가 없다"));
    let back = *tokens
        .get(bg)
        .unwrap_or_else(|| panic!("theme.slint 에 불투명 색 토큰 `{bg}` 가 없다"));
    contrast_ratio(front, back)
}

#[test]
fn text_tokens_meet_wcag_aa() {
    let tokens = hex_color_tokens(THEME_SLINT);
    assert!(
        !tokens.is_empty(),
        "theme.slint 에서 hex 색 토큰을 하나도 찾지 못했다 — 파서가 낡았다"
    );

    let mut failures = Vec::new();
    for (fg, bg, min) in TEXT_PAIRS {
        let ratio = ratio_of(&tokens, fg, bg);
        if ratio < *min {
            failures.push(format!("{fg} on {bg}: {ratio:.2}:1 < {min}:1"));
        }
    }
    assert!(
        failures.is_empty(),
        "WCAG AA(텍스트 4.5:1) 미달 — 토큰 교체 필요:\n{}",
        failures.join("\n")
    );
}

#[test]
fn ui_and_focus_ring_tokens_meet_wcag_non_text() {
    let tokens = hex_color_tokens(THEME_SLINT);

    let mut failures = Vec::new();
    for (fg, bg, min) in UI_PAIRS {
        let ratio = ratio_of(&tokens, fg, bg);
        if ratio < *min {
            failures.push(format!("{fg} on {bg}: {ratio:.2}:1 < {min}:1"));
        }
    }
    assert!(
        failures.is_empty(),
        "WCAG 1.4.11(비텍스트 3:1) 미달 — 포커스 링/경계가 배경에 묻힌다:\n{}",
        failures.join("\n")
    );
}

#[test]
fn focus_ring_tokens_are_defined_and_perceivable() {
    let tokens = hex_color_tokens(THEME_SLINT);
    assert!(
        tokens.contains_key("focus-ring-color"),
        "focus-ring-color 토큰 부재 — X7(포커스 링 부재)이 재발했다"
    );

    let width = length_token(THEME_SLINT, "focus-ring-width")
        .expect("focus-ring-width 토큰 부재 — 길이 토큰으로 정의해야 한다");
    // Why 2px 하한인가: 1px 은 저해상도/200% DPI 에서 배경과 섞여 "포커스가 어디인지"를
    // 못 알린다. 1.4.11 은 지각 가능성을 요구하므로 두께에도 하한을 둔다.
    assert!(
        width >= 2.0,
        "focus-ring-width={width}px — 2px 이상이어야 지각 가능하다(1.4.11)"
    );

    let offset = length_token(THEME_SLINT, "focus-ring-offset")
        .expect("focus-ring-offset 토큰 부재 — 링과 콘텐츠 사이 여백도 토큰이어야 한다");
    assert!(offset >= 0.0, "focus-ring-offset={offset}px — 음수 불가");
}

#[test]
fn focus_ring_is_applied_to_focusable_surfaces() {
    // 토큰만 만들고 아무 데도 안 쓰면 X7 은 "이름만 생긴" 상태로 남는다.
    for (file, source) in [("editor.slint", EDITOR_SLINT), ("table.slint", TABLE_SLINT)] {
        assert!(
            source.contains("Theme.focus-ring-color"),
            "{file} 에 포커스 링 색 적용이 없다 — 토큰이 미사용 상태다"
        );
        assert!(
            source.contains("Theme.focus-ring-width"),
            "{file} 에 포커스 링 두께 적용이 없다 — 색만 바뀌고 굵기는 그대로다"
        );
    }

    // 검색·치환·셀·제목 4개 입력이 실제로 has-focus 로 링을 켜는지 확인한다.
    for (file, source, marker) in [
        ("editor.slint", EDITOR_SLINT, "find-input.has-focus"),
        ("editor.slint", EDITOR_SLINT, "replace-input.has-focus"),
        ("table.slint", TABLE_SLINT, "cell-input.has-focus"),
        ("table.slint", TABLE_SLINT, "title-input.has-focus"),
    ] {
        assert!(
            source.contains(marker),
            "{file} 에 `{marker}` 조건 결선이 없다 — 링이 항상 켜지거나 항상 꺼진다"
        );
    }
}
