//! 경로 계층 — Sprint 7 `S7-1a` / ADR-S7 §2.3.
//!
//! Why: 사용자 설정(XDG) · 캐시(자동 저장) · 리포 로컬(`.local_data`)의 경계를 **한 곳에서만**
//! 해석해야 "실행 디렉터리에 따라 설정이 달라지는" 결함이 재발하지 않는다.
//! 환경 조회를 주입식으로 둔 이유: GUI·실파일·프로세스 환경 오염 없이 단위 테스트로 규칙을 고정한다.

use std::path::PathBuf;

/// XDG 기본 디렉터리 아래에 생성되는 앱 세그먼트.
pub const APP_DIR_NAME: &str = "pgml-editor";
/// 사용자 설정 파일명 — 구 `.local_data/.preferences` 의 신 경로 이름.
pub const PREFS_FILE_NAME: &str = "preferences.json";
/// 자동 저장 스냅샷이 들어가는 하위 디렉터리.
pub const AUTOSAVE_DIR_NAME: &str = "autosave";
/// 자동 저장 스냅샷 본문 파일명.
pub const SESSION_FILE_NAME: &str = "session.pgml";
/// 자동 저장 스냅샷 메타(원본 경로·시각) 파일명.
pub const SESSION_META_FILE_NAME: &str = "session.json";
/// 최근 문서 목록 파일명 — 캐시 등급 세션 파생 데이터 (ADR-S8 `D-S8-1=A`).
pub const RECENT_FILE_NAME: &str = "recent.json";
/// 구 경로 → 신 경로 1회 마이그레이션 완료 표식.
pub const MIGRATION_MARKER: &str = ".migrated_v1";
/// 리포 로컬 개발·테스트 산출물 루트 (전역 규칙 `/.local_data`).
pub const LEGACY_DATA_DIR: &str = ".local_data";

/// 해석된 경로 집합 — 이 구조체 밖에서 경로 문자열을 조립하지 않는다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PgmlPaths {
    /// 사용자 설정 디렉터리 (ADR-S7 `D-S7-2`).
    pub config_dir: PathBuf,
    /// 캐시·자동 저장 디렉터리.
    pub cache_dir: PathBuf,
    /// 리포 로컬 개발·테스트 산출물 디렉터리.
    pub data_dir: PathBuf,
}

impl PgmlPaths {
    /// 환경변수 조회자를 주입해 경로를 해석한다(**순수 함수** — 부수효과 없음).
    ///
    /// 우선순위: ① 앱 전용 오버라이드(`PGML_*_DIR`, **최종 디렉터리 자체**)
    /// → ② XDG 표준 변수 → ③ `$HOME` 파생 → ④ 구 경로(`.local_data`) 폴백.
    pub fn resolve<F>(lookup: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        let data_dir =
            non_empty(lookup("PGML_DATA_DIR")).unwrap_or_else(|| PathBuf::from(LEGACY_DATA_DIR));

        let config_dir = non_empty(lookup("PGML_CONFIG_DIR"))
            .or_else(|| non_empty(lookup("XDG_CONFIG_HOME")).map(|p| p.join(APP_DIR_NAME)))
            .or_else(|| non_empty(lookup("HOME")).map(|h| h.join(".config").join(APP_DIR_NAME)))
            // Why: 환경변수가 전무한 최소 컨테이너에서도 크래시 없이 동작해야 한다(구 경로 폴백).
            .unwrap_or_else(|| data_dir.clone());

        let cache_dir = non_empty(lookup("PGML_CACHE_DIR"))
            .or_else(|| non_empty(lookup("XDG_CACHE_HOME")).map(|p| p.join(APP_DIR_NAME)))
            .or_else(|| non_empty(lookup("HOME")).map(|h| h.join(".cache").join(APP_DIR_NAME)))
            .unwrap_or_else(|| data_dir.clone());

        Self {
            config_dir,
            cache_dir,
            data_dir,
        }
    }

    /// 실제 프로세스 환경에서 경로를 해석한다.
    pub fn from_env() -> Self {
        Self::resolve(|key| std::env::var(key).ok())
    }

    /// 사용자 설정 파일 경로.
    pub fn prefs_path(&self) -> PathBuf {
        self.config_dir.join(PREFS_FILE_NAME)
    }

    /// 자동 저장 디렉터리.
    pub fn autosave_dir(&self) -> PathBuf {
        self.cache_dir.join(AUTOSAVE_DIR_NAME)
    }

    /// 자동 저장 스냅샷 본문 경로.
    pub fn session_snapshot_path(&self) -> PathBuf {
        self.autosave_dir().join(SESSION_FILE_NAME)
    }

    /// 자동 저장 스냅샷 메타 경로.
    pub fn session_meta_path(&self) -> PathBuf {
        self.autosave_dir().join(SESSION_META_FILE_NAME)
    }

    /// 최근 문서 목록 경로 — 캐시 디렉터리 아래(ADR-S8 `D-S8-1=A`).
    ///
    /// Why 캐시인가: 최근 목록은 사용자 설정이 아니라 세션 파생 데이터다. `.local_data` 는
    /// 리포 내 개발·테스트 전용(S7 `D-S7-2=A`)이라 CWD 상대 경로가 되고, 그러면 실행
    /// 디렉터리마다 목록이 갈라진다(ADR-S8 R3).
    pub fn recent_path(&self) -> PathBuf {
        self.cache_dir.join(RECENT_FILE_NAME)
    }

    /// 구 설정 파일 경로(마이그레이션 원본 — **삭제 금지**, 롤백 자산).
    pub fn legacy_prefs_path(&self) -> PathBuf {
        self.data_dir.join(".preferences")
    }

    /// 마이그레이션 완료 표식 경로.
    pub fn migration_marker_path(&self) -> PathBuf {
        self.data_dir.join(MIGRATION_MARKER)
    }
}

/// 빈 문자열·공백만 있는 값은 "미설정"으로 취급한다.
/// Why: 셸에서 `XDG_CONFIG_HOME=` 로 빈 값을 export 하는 경우가 흔하다.
fn non_empty(value: Option<String>) -> Option<PathBuf> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// 테스트용 고정 환경 조회자 — 실제 프로세스 환경을 건드리지 않는다.
    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |key| map.get(key).cloned()
    }

    #[test]
    fn xdg_vars_take_precedence() {
        let paths = PgmlPaths::resolve(env(&[
            ("XDG_CONFIG_HOME", "/xdg/conf"),
            ("XDG_CACHE_HOME", "/xdg/cache"),
            ("HOME", "/home/u"),
        ]));
        assert_eq!(paths.config_dir, PathBuf::from("/xdg/conf/pgml-editor"));
        assert_eq!(paths.cache_dir, PathBuf::from("/xdg/cache/pgml-editor"));
        assert_eq!(paths.data_dir, PathBuf::from(".local_data"));
    }

    #[test]
    fn home_fallback_derives_dot_config_and_cache() {
        let paths = PgmlPaths::resolve(env(&[("HOME", "/home/u")]));
        assert_eq!(paths.config_dir, PathBuf::from("/home/u/.config/pgml-editor"));
        assert_eq!(paths.cache_dir, PathBuf::from("/home/u/.cache/pgml-editor"));
    }

    #[test]
    fn app_overrides_win_over_xdg() {
        // PGML_*_DIR 은 앱 디렉터리 자체다 — pgml-editor 세그먼트를 덧붙이지 않는다.
        let paths = PgmlPaths::resolve(env(&[
            ("PGML_CONFIG_DIR", "/custom/conf"),
            ("PGML_CACHE_DIR", "/custom/cache"),
            ("PGML_DATA_DIR", "/custom/data"),
            ("XDG_CONFIG_HOME", "/xdg/conf"),
            ("XDG_CACHE_HOME", "/xdg/cache"),
            ("HOME", "/home/u"),
        ]));
        assert_eq!(paths.config_dir, PathBuf::from("/custom/conf"));
        assert_eq!(paths.cache_dir, PathBuf::from("/custom/cache"));
        assert_eq!(paths.data_dir, PathBuf::from("/custom/data"));
    }

    #[test]
    fn no_env_falls_back_to_local_data() {
        let paths = PgmlPaths::resolve(env(&[]));
        assert_eq!(paths.config_dir, PathBuf::from(LEGACY_DATA_DIR));
        assert_eq!(paths.cache_dir, PathBuf::from(LEGACY_DATA_DIR));
        assert_eq!(paths.data_dir, PathBuf::from(LEGACY_DATA_DIR));
    }

    #[test]
    fn empty_values_are_ignored() {
        let paths = PgmlPaths::resolve(env(&[
            ("XDG_CONFIG_HOME", "   "),
            ("XDG_CACHE_HOME", ""),
            ("HOME", "/home/u"),
        ]));
        assert_eq!(paths.config_dir, PathBuf::from("/home/u/.config/pgml-editor"));
        assert_eq!(paths.cache_dir, PathBuf::from("/home/u/.cache/pgml-editor"));
    }

    #[test]
    fn derived_paths_match_contract() {
        let paths = PgmlPaths::resolve(env(&[
            ("XDG_CONFIG_HOME", "/xdg/conf"),
            ("XDG_CACHE_HOME", "/xdg/cache"),
        ]));
        assert_eq!(
            paths.prefs_path(),
            PathBuf::from("/xdg/conf/pgml-editor/preferences.json")
        );
        assert_eq!(
            paths.autosave_dir(),
            PathBuf::from("/xdg/cache/pgml-editor/autosave")
        );
        assert_eq!(
            paths.session_snapshot_path(),
            PathBuf::from("/xdg/cache/pgml-editor/autosave/session.pgml")
        );
        assert_eq!(
            paths.session_meta_path(),
            PathBuf::from("/xdg/cache/pgml-editor/autosave/session.json")
        );
        // ADR-S8 `D-S8-1=A` — 최근 목록은 캐시 루트 바로 아래(자동 저장 하위 아님).
        assert_eq!(
            paths.recent_path(),
            PathBuf::from("/xdg/cache/pgml-editor/recent.json")
        );
    }

    #[test]
    fn recent_path_honours_cache_override() {
        let paths = PgmlPaths::resolve(env(&[("PGML_CACHE_DIR", "/custom/cache")]));
        assert_eq!(
            paths.recent_path(),
            PathBuf::from("/custom/cache/recent.json"),
            "오버라이드가 최근 목록에도 적용되어야 한다"
        );
    }

    #[test]
    fn legacy_and_marker_paths_live_under_data_dir() {
        let paths = PgmlPaths::resolve(env(&[("PGML_DATA_DIR", "/repo/.local_data")]));
        assert_eq!(
            paths.legacy_prefs_path(),
            PathBuf::from("/repo/.local_data/.preferences")
        );
        assert_eq!(
            paths.migration_marker_path(),
            PathBuf::from("/repo/.local_data/.migrated_v1")
        );
    }
}
