//! 전량 치환 sweep 회귀 — Sprint 8 `S8-4` / `S8-5`.
//!
//! # 이 테스트가 고정하는 것
//!
//! `S8-4` 계약은 "`editor.slint` 의 사용자향 `Text { text: "…" }` 중 `strings.*` 바인딩이
//! 아닌 것 = 0" 이다. 문자열 목록을 사람이 관리하면 반드시 낡으므로, **파일을 직접 스캔**해
//! 하드코딩이 다시 들어오는 순간 실패하게 만든다.
//!
//! # 허용 목록 (`ADR-S8 §2.2`)
//!
//! ① 제품·포맷 고유명(`PGML` · `WYSIWYG` · `HTML` · `Markdown` · `PDF` · `Untitled.pgml`)
//! ② 아이콘 글리프(ASCII 알파벳이 없는 문자열 — 이모지·기호·전각 문자)
//!
//! 표면 라벨이 늘면 `strings` 필드 또는 허용 목록 **둘 중 하나**를 반드시 갱신해야 한다.

use pgml_editor::i18n::catalog::{KEYS, RUST_ONLY_KEYS, SLINT_KEYS};
use pgml_editor::i18n::{Locale, embedded};

/// 표면 파일 원문 — 테스트 시점의 실제 UI 정의를 읽는다.
const EDITOR_SLINT: &str = include_str!("../ui/editor.slint");
const TYPES_SLINT: &str = include_str!("../ui/types.slint");
const TABLE_SLINT: &str = include_str!("../ui/components/table.slint");

/// `text: "…";` 형태의 **순수 리터럴** 대입만 뽑는다(표현식·`<=>` 바인딩은 제외).
///
/// Why 직접 파싱인가: 정규식 크레이트를 dev-dependency 로 늘리지 않고도
/// "리터럴만" 이라는 조건을 정확히 표현할 수 있다.
fn literal_text_values(source: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (idx, line) in source.lines().enumerate() {
        let bytes = line.as_bytes();
        let mut from = 0usize;
        while let Some(rel) = line[from..].find("text:") {
            let at = from + rel;
            // Why 이전 문자 검사: `tooltip-text:` 의 꼬리 `text:` 를 오탐하지 않는다.
            let standalone = at == 0
                || !matches!(
                    bytes[at - 1] as char,
                    'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.'
                );
            if standalone {
                let mut i = at + "text:".len();
                while i < bytes.len() && bytes[i] == b' ' {
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'"'
                    && let Some(len) = line[i + 1..].find('"')
                {
                    let value = &line[i + 1..i + 1 + len];
                    // Why `;` 를 요구하는가: `"[" + run.footnote + "]"` 같은
                    // 문자열 연결식은 리터럴 라벨이 아니다.
                    let rest = line[i + 1 + len + 1..].trim_start();
                    if rest.starts_with(';') {
                        out.push((idx + 1, value.to_string()));
                    }
                }
            }
            from = at + "text:".len();
        }
    }
    out
}

/// ASCII 알파벳을 포함하는가 — 아이콘 글리프와 사람이 읽는 문구를 가르는 기준.
fn has_ascii_letter(value: &str) -> bool {
    value.chars().any(|c| c.is_ascii_alphabetic())
}

#[test]
fn editor_slint_has_no_hardcoded_user_facing_text() {
    // 허용 목록 = ADR-S8 §2.2 가 정한 제품·포맷 고유명만.
    // 여기에 일반 표면 라벨을 추가하면 sweep 이 무의미해진다.
    const ALLOWED: [&str; 2] = ["PGML Editor", "WYSIWYG"];

    let offenders: Vec<String> = literal_text_values(EDITOR_SLINT)
        .into_iter()
        .filter(|(_, value)| has_ascii_letter(value) && !ALLOWED.contains(&value.as_str()))
        .map(|(line, value)| format!("editor.slint:{line} → \"{value}\""))
        .collect();

    assert!(
        offenders.is_empty(),
        "strings.* 바인딩이 아닌 사용자향 텍스트가 남아 있다(S8-4):\n  {}",
        offenders.join("\n  ")
    );
}

#[test]
fn editor_slint_tooltips_are_locale_bound() {
    // Why 별도 검사인가: 툴팁은 화면에 항상 보이지 않아 sweep 에서 눈에 띄지 않는다.
    let offenders: Vec<&str> = EDITOR_SLINT
        .lines()
        .filter(|line| line.contains("tooltip-text: \""))
        .collect();

    assert!(
        offenders.is_empty(),
        "툴팁이 하드코딩됐다 — strings.* 를 써야 한다(S8-4):\n  {}",
        offenders.join("\n  ")
    );
}

#[test]
fn component_files_have_no_hardcoded_labels() {
    // Why 두 파일도 검사하는가: 공용 타입·표 컴포넌트가 라벨을 들고 있으면 sweep 이 샌다.
    // (표 컴포넌트의 "+"/"✕" 는 글리프라 ASCII 알파벳이 없다 — 통과해야 정상)
    for (name, source) in [
        ("types.slint", TYPES_SLINT),
        ("components/table.slint", TABLE_SLINT),
    ] {
        let offenders: Vec<String> = literal_text_values(source)
            .into_iter()
            .filter(|(_, value)| has_ascii_letter(value))
            .map(|(line, value)| format!("{name}:{line} → \"{value}\""))
            .collect();
        assert!(
            offenders.is_empty(),
            "하드코딩 라벨이 남아 있다:\n  {}",
            offenders.join("\n  ")
        );
    }
}

#[test]
fn window_title_is_the_only_allowed_literal_title() {
    // Why: 창 제목은 제품명이라 번역 대상이 아니지만, 다른 `title:` 이 늘면 검토가 필요하다.
    // Why 리터럴만 거르는가: 표 제목(`title: line.table-title;`)은 문서 데이터 바인딩이다.
    let titles: Vec<&str> = EDITOR_SLINT
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            trimmed
                .strip_prefix("title: \"")
                .map(|_| trimmed)
        })
        .collect();

    assert_eq!(titles, vec!["title: \"PGML Editor — Ethereal\";"]);
}

#[test]
fn dialog_labels_are_not_assigned_as_literals() {
    // Why: 파일 대화상자 제목·안내·버튼은 메뉴 클릭 시점에 대입된다 — 초기값만 보면 놓친다.
    let offenders: Vec<&str> = EDITOR_SLINT
        .lines()
        .filter(|line| {
            let t = line.trim();
            (t.starts_with("root.dialog-title = ")
                || t.starts_with("root.dialog-placeholder = ")
                || t.starts_with("root.dialog-confirm-text = "))
                && t.contains('"')
        })
        .collect();

    assert!(
        offenders.is_empty(),
        "대화상자 라벨이 하드코딩됐다(S8-4):\n  {}",
        offenders.join("\n  ")
    );
}

// ── S8-5: Slint 최소 스모크 ─────────────────────────────────────────

/// `export struct Strings { … }` 의 필드 수 — Slint 표면이 실제로 받는 라벨 개수.
fn strings_field_count(types_slint: &str) -> usize {
    let mut inside = false;
    let mut count = 0usize;
    for line in types_slint.lines() {
        let t = line.trim();
        if !inside {
            if t.starts_with("export struct Strings {") {
                inside = true;
            }
            continue;
        }
        if t.starts_with('}') {
            break;
        }
        if t.is_empty() || t.starts_with("//") {
            continue;
        }
        // 필드는 `이름: string,` 한 줄 형태다.
        if t.ends_with(',') && t.contains(':') {
            count += 1;
        }
    }
    count
}

#[test]
fn slint_strings_field_count_matches_catalog() {
    // Why count 비교인가: 이름 대조는 kebab↔snake 변환 규칙에 의존해 취약하다.
    // 개수만 맞춰도 "카탈로그에 키를 추가하고 Slint 필드를 잊는" 회귀는 잡힌다.
    let fields = strings_field_count(TYPES_SLINT);
    assert_eq!(
        fields,
        SLINT_KEYS.len(),
        "types.slint 의 Strings 필드 수({fields})가 SLINT_KEYS({})와 다르다",
        SLINT_KEYS.len()
    );
}

#[test]
fn locale_key_sets_match_catalog_and_partition() {
    let ko = embedded(Locale::Ko);
    let en = embedded(Locale::En);

    assert_eq!(ko.len(), KEYS.len(), "ko 키 수가 KEYS 와 다르다");
    assert_eq!(en.len(), KEYS.len(), "en 키 수가 KEYS 와 다르다");
    assert_eq!(
        SLINT_KEYS.len() + RUST_ONLY_KEYS.len(),
        KEYS.len(),
        "SLINT_KEYS + RUST_ONLY_KEYS 가 KEYS 를 분할해야 한다"
    );
}

#[test]
fn english_locale_has_no_korean_leftovers() {
    // Why: en 카탈로그에 한글이 남으면 "en 을 골랐는데 한국어가 보인다"가 된다.
    let hangul = |v: &str| v.chars().any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c));
    let en = embedded(Locale::En);
    let leftovers: Vec<&str> = en
        .iter()
        .filter(|(_, v)| hangul(v))
        .map(|(k, _)| k.as_str())
        .collect();

    assert!(leftovers.is_empty(), "en 에 한국어가 남았다: {leftovers:?}");
}
