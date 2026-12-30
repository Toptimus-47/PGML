//! i18n 코어 — Sprint 8 `S8-3` / ADR-S8 §2.2 (`D-S8-2=A` · `D-S8-3=A` · `D-S8-4=A`).
//!
//! # 왜 "단일 카탈로그 + 단일 구조체" 인가
//!
//! 개별 `string` 속성을 100개 주입하면 `editor.slint` 가 비대해지고 키를 추가할 때마다
//! JSON·구조체·속성 3곳을 고쳐야 한다(ADR-S8 `D-S8-2=A`). 표면은 `Strings` **하나**만 받는다.
//!
//! # 폴백 규칙 (`D-S8-3=A`)
//!
//! ① 로케일 값 → ② ko 값 → ③ **키 원문**. 절대 빈 문자열을 반환하지 않는다.
//! 로딩 실패(파일 부재·파싱 오류)는 **내장 ko** 로 폴백하고 사유를 1회 알린다.

pub mod catalog;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 내장 ko 카탈로그 — 파일이 없어도 라벨이 비지 않는다(ADR-S8 §2.2 폴백).
pub const BUILTIN_KO: &str = include_str!("../../assets/locales/ko.json");
/// 내장 en 카탈로그 — ko 키 전량과 1:1(`D-S8-4=A`, 단위 테스트로 강제).
pub const BUILTIN_EN: &str = include_str!("../../assets/locales/en.json");

/// 사용자 편집 로케일 디렉터리 오버라이드(선택) — 미설정이면 내장 카탈로그를 쓴다.
pub const LOCALE_DIR_ENV: &str = "PGML_LOCALE_DIR";

/// 지원 로케일. 기본값은 ko 이며 설정 파일에서 `#[serde(default)]` 로 복원된다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    #[default]
    Ko,
    En,
}

impl Locale {
    /// 파일명·설정 값에 쓰는 코드.
    pub fn code(self) -> &'static str {
        match self {
            Locale::Ko => "ko",
            Locale::En => "en",
        }
    }

    /// 코드 → 로케일. 알 수 없는 값은 `None`(호출부가 ko 로 폴백).
    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "ko" => Some(Locale::Ko),
            "en" => Some(Locale::En),
            _ => None,
        }
    }

    /// 지원 로케일 전량 — 검사(키 집합 동일)가 순회하는 정본 목록.
    pub fn all() -> [Locale; 2] {
        [Locale::Ko, Locale::En]
    }
}

/// `키 → 문구` 평면 카탈로그.
pub type Catalog = BTreeMap<String, String>;

/// 로딩 결과 — 표면 계층이 폴백 토스트 표시 여부를 결정한다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadOutcome {
    /// 정상 로드(내장 포함).
    Loaded,
    /// 폴백 발생 — 사유 1줄(사용자향).
    Fallback(String),
}

/// JSON 원문을 카탈로그로 파싱한다. 실패는 `None`(호출부가 폴백 결정).
pub fn parse_catalog(json: &str) -> Option<Catalog> {
    serde_json::from_str::<Catalog>(json).ok()
}

/// 내장 카탈로그.
///
/// Why `unwrap_or_default` 인가: 내장 JSON 은 단위 테스트로 검증되지만, 만약 깨져도
/// 앱이 죽는 것보다는 키 원문 표시(`lookup` ③)가 낫다.
pub fn embedded(locale: Locale) -> Catalog {
    let raw = match locale {
        Locale::Ko => BUILTIN_KO,
        Locale::En => BUILTIN_EN,
    };
    parse_catalog(raw).unwrap_or_default()
}

/// 키 조회 — ① 카탈로그 값 → ② 내장 ko 값 → ③ 키 원문(빈 문자열 금지, `D-S8-3=A`).
pub fn lookup(catalog: &Catalog, key: &str) -> String {
    if let Some(v) = catalog.get(key).filter(|v| !v.trim().is_empty()) {
        return v.clone();
    }
    let ko = embedded(Locale::Ko);
    if let Some(v) = ko.get(key).filter(|v| !v.trim().is_empty()) {
        return v.clone();
    }
    key.to_string()
}

/// 키 조회 + `{이름}` 자리표시자 치환 — S8-4 동적 토스트용.
///
/// Why 접두어 분해가 아니라 치환인가: 어순이 로케일마다 다르므로(`Error saving: {error}` 대
/// `저장 실패: {error}`) 문구 전체를 카탈로그가 소유해야 한다. 호출부는 인자만 넘긴다.
pub fn lookup_fmt(catalog: &Catalog, key: &str, args: &[(&str, String)]) -> String {
    let mut text = lookup(catalog, key);
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

/// 로케일 단문 조회 — 내장 카탈로그 기준. Rust 동적 문자열(토스트)이 쓴다.
pub fn tr(locale: &Locale, key: &str) -> String {
    lookup(&embedded(*locale), key)
}

/// 로케일 조회 + 자리표시자 치환 (`tr` + [`lookup_fmt`]).
pub fn tr_fmt(locale: &Locale, key: &str, args: &[(&str, String)]) -> String {
    lookup_fmt(&embedded(*locale), key, args)
}

/// `PGML_LOCALE_DIR` 오버라이드 조회 — 없으면 `None`(내장 사용).
fn locale_dir_from_env() -> Option<PathBuf> {
    std::env::var(LOCALE_DIR_ENV)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// 앱 경로 기준 로케일 문자열 로드(시작 시퀀스 ②-b 진입점).
pub fn load_strings(locale: &Locale) -> (crate::Strings, LoadOutcome) {
    match locale_dir_from_env() {
        Some(dir) => load_strings_in(Some(&dir), *locale),
        None => (catalog::build(&embedded(*locale)), LoadOutcome::Loaded),
    }
}

/// 디렉터리 기반 로드 — 실패하면 **내장 ko** 로 폴백한다(ADR-S8 §2.2).
///
/// Why 디렉터리를 인자로 받는가: 파일 부재·파싱 오류 경로를 GUI 없이 단위 테스트로 고정한다.
pub fn load_strings_in(dir: Option<&Path>, locale: Locale) -> (crate::Strings, LoadOutcome) {
    let Some(dir) = dir else {
        return (catalog::build(&embedded(locale)), LoadOutcome::Loaded);
    };
    let path = dir.join(format!("{}.json", locale.code()));
    match std::fs::read_to_string(&path) {
        Ok(text) => match parse_catalog(&text) {
            Some(cat) if !cat.is_empty() => (catalog::build(&cat), LoadOutcome::Loaded),
            _ => (
                catalog::build(&embedded(Locale::Ko)),
                LoadOutcome::Fallback(tr_fmt(
                    &locale,
                    "toast.locale_parse_failed",
                    &[("path", path.display().to_string())],
                )),
            ),
        },
        Err(e) => (
            catalog::build(&embedded(Locale::Ko)),
            LoadOutcome::Fallback(tr_fmt(
                &locale,
                "toast.locale_read_failed",
                &[
                    ("path", path.display().to_string()),
                    ("error", e.to_string()),
                ],
            )),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 전역 규칙상 테스트 산출물은 `.local_data` 아래에만 만든다.
    fn temp_dir(tag: &str) -> PathBuf {
        let dir = PathBuf::from(crate::paths::LEGACY_DATA_DIR)
            .join("s8_tests")
            .join(format!("i18n_{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn builtin_catalogs_parse() {
        for locale in Locale::all() {
            let cat = embedded(locale);
            assert!(
                !cat.is_empty(),
                "내장 {} 카탈로그가 비었다 — include_str! 경로 확인",
                locale.code()
            );
        }
    }

    #[test]
    fn ko_and_en_have_identical_key_sets() {
        let ko = embedded(Locale::Ko);
        let en = embedded(Locale::En);

        let mut ko_keys: Vec<&String> = ko.keys().collect();
        let mut en_keys: Vec<&String> = en.keys().collect();
        ko_keys.sort();
        en_keys.sort();
        assert_eq!(ko_keys, en_keys, "ko/en 키 집합이 1:1 이어야 한다(D-S8-4)");
    }

    #[test]
    fn no_locale_value_is_empty() {
        for locale in Locale::all() {
            for (key, value) in embedded(locale) {
                assert!(
                    !value.trim().is_empty(),
                    "{} 의 '{key}' 가 빈 값이다 — 빈 라벨은 UI 를 비운다",
                    locale.code()
                );
            }
        }
    }

    #[test]
    fn ko_is_fully_korean_and_en_is_not() {
        let ko = embedded(Locale::Ko);
        let en = embedded(Locale::En);
        // Why 개수 비교인가: 문구 하나하나의 언어 판정은 취약하다. "ko 에는 한글이 있고
        // en 에는 한글이 없다"는 성질만 고정해도 "ko 만 완비하고 en 은 반쪽" 회귀를 잡는다.
        let count_hangul = |cat: &Catalog| {
            cat.values()
                .filter(|v| v.chars().any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c)))
                .count()
        };
        assert!(
            count_hangul(&ko) > 0,
            "ko 로케일에 한국어 문구가 있어야 한다"
        );
        assert_eq!(
            count_hangul(&en),
            0,
            "en 로케일에 한국어가 남아 있으면 안 된다"
        );
    }

    #[test]
    fn tr_falls_back_to_key_when_missing_everywhere() {
        assert_eq!(
            tr(&Locale::En, "no.such.key"),
            "no.such.key",
            "키 누락은 빈 문자열이 아니라 키 원문"
        );
    }

    #[test]
    fn tr_uses_locale_value() {
        assert_eq!(tr(&Locale::Ko, "recent.empty"), "최근 문서가 없습니다");
        assert_eq!(tr(&Locale::En, "recent.empty"), "No recent documents");
    }

    #[test]
    fn tr_fmt_substitutes_placeholders_per_locale() {
        // Why: 어순이 로케일마다 다르므로 문구 전체가 카탈로그 소유여야 한다(S8-4).
        let name = "a.pgml".to_string();
        assert_eq!(
            tr_fmt(&Locale::Ko, "toast.saved", &[("name", name.clone())]),
            "저장됨: a.pgml"
        );
        assert_eq!(
            tr_fmt(&Locale::En, "toast.saved", &[("name", name)]),
            "Saved: a.pgml"
        );
    }

    #[test]
    fn tr_fmt_keeps_unknown_placeholder_untouched() {
        // Why: 인자를 빠뜨린 호출이 조용히 문구를 지우지 않게 한다 — 원문 유지가 안전하다.
        assert_eq!(
            tr_fmt(&Locale::Ko, "toast.saved", &[]),
            "저장됨: {name}",
            "치환 인자가 없으면 자리표시자가 그대로 남는다"
        );
    }

    #[test]
    fn lookup_falls_back_to_ko_for_missing_en_value() {
        // Why: 사용자 편집 로케일에서 en 키가 비었을 때 한국어로 채워 UI 가 비지 않게 한다.
        let mut partial = Catalog::new();
        partial.insert("recent.empty".to_string(), "   ".to_string());
        assert_eq!(lookup(&partial, "recent.empty"), "최근 문서가 없습니다");
    }

    #[test]
    fn load_strings_in_falls_back_to_builtin_ko_on_broken_file() {
        let dir = temp_dir("broken");
        std::fs::write(dir.join("en.json"), "{ not json").unwrap();

        let (strings, outcome) = load_strings_in(Some(&dir), Locale::En);
        assert!(
            matches!(outcome, LoadOutcome::Fallback(_)),
            "폴백 사유가 보고돼야 한다"
        );
        assert_eq!(
            strings.recent_empty, "최근 문서가 없습니다",
            "폴백은 내장 ko 문구를 써야 한다(빈 라벨 금지)"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_strings_in_reads_override_file() {
        let dir = temp_dir("override");
        std::fs::write(
            dir.join("en.json"),
            r#"{"recent.empty":"Custom empty text"}"#,
        )
        .unwrap();

        let (strings, outcome) = load_strings_in(Some(&dir), Locale::En);
        assert_eq!(outcome, LoadOutcome::Loaded);
        assert_eq!(strings.recent_empty, "Custom empty text");
        // Why ko 폴백 확인: 오버라이드에 없는 키는 ko 문구로 채워진다.
        assert_eq!(strings.cloud_badge, "미구현");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
