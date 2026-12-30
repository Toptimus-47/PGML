//! 설정 관리 — Sprint 7 `S7-1b` / ADR-S7 §2.3.
//!
//! Why: 설정 경로를 [`PgmlPaths`] 로 위임해 "실행 디렉터리에 따라 값이 달라지는" 결함을 없앤다.
//! 구 경로(`.local_data/.preferences`)는 **삭제하지 않고 1회 복사**만 하며, 어느 단계든 실패하면
//! 신 경로를 덮어쓰지 않고 구 경로를 계속 사용한다(롤백 자산 보존).

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;

use crate::i18n::Locale;
use crate::paths::PgmlPaths;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TableEditMode {
    #[default]
    Wysiwyg,
    Hybrid,
    Text,
}

impl TableEditMode {
    /// Slint 인덱스로 변환한다(0=Wysiwyg, 1=Hybrid, 2=Text) — `table-edit-mode` 속성 계약.
    ///
    /// Why 코어에 두는가: 시작 시퀀스(`main.rs`)와 설정 화면 재로드(`S7-5a`)가 **같은 매핑**을
    /// 써야 한다. 두 곳에 복제하면 설정 화면에서 고른 모드가 재시작 후 다른 값으로 보인다.
    pub fn to_index(&self) -> i32 {
        match self {
            TableEditMode::Wysiwyg => 0,
            TableEditMode::Hybrid => 1,
            TableEditMode::Text => 2,
        }
    }

    /// Slint 인덱스에서 복원한다 — 범위 밖 값은 기본값(`Wysiwyg`)으로 폴백한다.
    pub fn from_index(index: i32) -> Self {
        match index {
            1 => TableEditMode::Hybrid,
            2 => TableEditMode::Text,
            _ => TableEditMode::Wysiwyg,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preferences {
    pub font_paths: Vec<String>,
    #[serde(default)]
    pub table_edit_mode: TableEditMode,
    /// 표면 언어 — 기본 ko(ADR-S8 §2.2). S7 이 XDG 경로를 확정했으므로 필드 추가만으로 동작한다.
    #[serde(default)]
    pub language: Locale,
}

impl Preferences {
    /// 폰트 경로 기본값을 채운 설정.
    fn with_default_fonts() -> Self {
        Self {
            font_paths: get_default_font_paths(),
            table_edit_mode: TableEditMode::Wysiwyg,
            language: Locale::Ko,
        }
    }
}

/// 구 경로 → 신 경로 1회 이전 결과. 표면 계층이 토스트 1회 표시 여부를 결정한다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationOutcome {
    /// 이전할 것이 없거나 이미 완료됨.
    NotNeeded,
    /// 이번 실행에서 이전을 수행했다.
    Migrated,
    /// 이전 실패 — 사유 1줄. 구 경로를 계속 사용한다.
    Failed(String),
}

/// 설정 로드 결과 + 마이그레이션 보고.
#[derive(Debug, Clone)]
pub struct PrefsLoad {
    pub prefs: Preferences,
    pub migration: MigrationOutcome,
}

#[cfg(target_os = "linux")]
fn get_default_font_paths() -> Vec<String> {
    vec![
        "/usr/share/fonts/truetype/nanum/NanumGothic.ttf".to_string(),
        "/usr/share/fonts/truetype/nanum/NanumBarunGothic.ttf".to_string(),
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc".to_string(),
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".to_string(),
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf".to_string(),
    ]
}

#[cfg(target_os = "windows")]
fn get_default_font_paths() -> Vec<String> {
    vec![
        "C:\\Windows\\Fonts\\malgun.ttf".to_string(),
        "C:\\Windows\\Fonts\\arial.ttf".to_string(),
        "C:\\Windows\\Fonts\\consola.ttf".to_string(),
    ]
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
fn get_default_font_paths() -> Vec<String> {
    vec![
        "/System/Library/Fonts/AppleSDGothicNeo.ttc".to_string(),
        "/System/Library/Fonts/Helvetica.ttc".to_string(),
        "/Library/Fonts/Arial.ttf".to_string(),
    ]
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "windows",
    target_os = "macos",
    target_os = "ios"
)))]
fn get_default_font_paths() -> Vec<String> {
    Vec::new()
}

/// 프로세스 환경 기준으로 설정을 로드한다(기존 호출부 호환 API).
pub fn load_preferences() -> Preferences {
    load_preferences_with_report(&PgmlPaths::from_env()).prefs
}

/// 경로 집합을 명시해 설정을 로드하고 마이그레이션 결과를 함께 돌려준다.
pub fn load_preferences_with_report(paths: &PgmlPaths) -> PrefsLoad {
    // 1) 신 경로에 이미 설정이 있으면 그것이 정본이다.
    if let Some(prefs) = read_prefs(&paths.prefs_path()) {
        return PrefsLoad {
            prefs,
            migration: MigrationOutcome::NotNeeded,
        };
    }

    // 2) 구 경로 1회 이전 시도.
    let migration = migrate_legacy_preferences(paths);
    if let Some(prefs) = read_prefs(&paths.prefs_path()) {
        return PrefsLoad { prefs, migration };
    }

    // Why: 이전이 실패한 경우 신 경로를 기본값으로 덮어쓰지 않는다 —
    //      사용자의 구 설정을 잃지 않고 다음 실행에서 재시도 여지를 남긴다.
    if let MigrationOutcome::Failed(_) = migration {
        return PrefsLoad {
            prefs: Preferences::with_default_fonts(),
            migration,
        };
    }

    // 3) 첫 실행 — 기본값을 저장하고 사용한다.
    let prefs = Preferences::with_default_fonts();
    save_preferences_to(paths, &prefs);
    PrefsLoad { prefs, migration }
}

/// 구 경로 설정을 신 경로로 **복사**한다(삭제 금지).
///
/// 순서: 표식 확인 → 원본 존재 확인 → 원본 유효성 검증 → 복사 → 사본 검증 → 표식 생성.
/// 어느 단계든 실패하면 `Failed` 를 돌려주고 구 경로 사용을 유지한다.
pub fn migrate_legacy_preferences(paths: &PgmlPaths) -> MigrationOutcome {
    let marker = paths.migration_marker_path();
    if marker.exists() {
        return MigrationOutcome::NotNeeded;
    }

    let legacy = paths.legacy_prefs_path();
    if !legacy.exists() {
        return MigrationOutcome::NotNeeded;
    }

    let target = paths.prefs_path();
    if target.exists() {
        // 이미 신 경로에 설정이 있다 → 이전 불필요, 표식만 남겨 반복 검사를 끝낸다.
        let _ = write_marker(&marker);
        return MigrationOutcome::NotNeeded;
    }

    let content = match fs::read_to_string(&legacy) {
        Ok(c) => c,
        Err(e) => return MigrationOutcome::Failed(format!("구 설정 읽기 실패: {}", e)),
    };
    if serde_json::from_str::<Preferences>(&content).is_err() {
        // Why: 깨진 구 설정을 그대로 옮기면 신 경로도 깨진다 — 이전하지 않는다.
        return MigrationOutcome::Failed("구 설정 형식이 올바르지 않습니다".to_string());
    }

    if let Err(e) = write_atomic(&target, &content) {
        return MigrationOutcome::Failed(format!("신 설정 경로 쓰기 실패: {}", e));
    }
    if serde_json::from_str::<Preferences>(&read_or_empty(&target)).is_err() {
        return MigrationOutcome::Failed("이전 사본 검증 실패".to_string());
    }

    // Why: 표식 생성 실패는 치명적이지 않다 — 다음 실행에서 target 존재로 재이전을 건너뛴다.
    let _ = write_marker(&marker);
    MigrationOutcome::Migrated
}

/// 프로세스 환경 기준으로 설정을 저장한다(기존 호출부 호환 API).
pub fn save_preferences(prefs: &Preferences) {
    save_preferences_to(&PgmlPaths::from_env(), prefs);
}

/// 경로 집합을 명시해 설정을 원자적으로 저장한다.
pub fn save_preferences_to(paths: &PgmlPaths, prefs: &Preferences) {
    if let Ok(content) = serde_json::to_string_pretty(prefs) {
        let _ = write_atomic(&paths.prefs_path(), &content);
    }
}

fn read_prefs(path: &Path) -> Option<Preferences> {
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str::<Preferences>(&content).ok()
}

fn read_or_empty(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

/// 부모 디렉터리를 만들고 임시 파일 → rename 으로 원자 교체한다.
/// Why: 설정 파일이 부분 기록으로 깨지면 다음 실행에서 사용자 설정이 소실된다.
/// Why: 구현 정본은 [`crate::fs_atomic`] 이다 — 자동 저장 스냅샷과 같은 규칙을 공유한다.
fn write_atomic(path: &Path, content: &str) -> io::Result<()> {
    crate::fs_atomic::write_atomic(path, content)
}

fn write_marker(marker: &Path) -> io::Result<()> {
    if let Some(dir) = marker.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    fs::write(marker, "1")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// 전역 규칙상 테스트 산출물은 `.local_data` 아래에만 만든다.
    /// Why: 병렬 실행 충돌을 피하려고 테스트마다 고유 디렉터리를 쓴다.
    struct TempPaths {
        root: PathBuf,
        paths: PgmlPaths,
    }

    impl TempPaths {
        fn new(label: &str) -> Self {
            let root = PathBuf::from(crate::paths::LEGACY_DATA_DIR)
                .join("s7_tests")
                .join(format!("{}_{}", label, std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let paths = PgmlPaths::resolve(|key| match key {
                "PGML_CONFIG_DIR" => Some(root.join("conf").to_string_lossy().to_string()),
                "PGML_CACHE_DIR" => Some(root.join("cache").to_string_lossy().to_string()),
                "PGML_DATA_DIR" => Some(root.join("data").to_string_lossy().to_string()),
                _ => None,
            });
            Self { root, paths }
        }
    }

    impl Drop for TempPaths {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn write_legacy(paths: &PgmlPaths, content: &str) {
        if let Some(dir) = paths.legacy_prefs_path().parent() {
            fs::create_dir_all(dir).expect("legacy dir");
        }
        fs::write(paths.legacy_prefs_path(), content).expect("legacy write");
    }

    #[test]
    fn first_run_writes_defaults_to_new_path() {
        let t = TempPaths::new("first_run");
        let loaded = load_preferences_with_report(&t.paths);
        assert_eq!(loaded.migration, MigrationOutcome::NotNeeded);
        assert!(
            t.paths.prefs_path().exists(),
            "신 경로에 기본 설정이 저장되어야 한다"
        );
    }

    #[test]
    fn legacy_prefs_are_migrated_once_and_source_kept() {
        let t = TempPaths::new("migrate");
        write_legacy(
            &t.paths,
            r#"{"font_paths":["/tmp/f.ttf"],"table_edit_mode":"Hybrid"}"#,
        );

        let loaded = load_preferences_with_report(&t.paths);
        assert_eq!(loaded.migration, MigrationOutcome::Migrated);
        assert_eq!(loaded.prefs.table_edit_mode, TableEditMode::Hybrid);
        assert_eq!(loaded.prefs.font_paths, vec!["/tmp/f.ttf".to_string()]);
        assert!(
            t.paths.migration_marker_path().exists(),
            "마이그레이션 표식 필요"
        );
        assert!(
            t.paths.legacy_prefs_path().exists(),
            "구 파일은 삭제 금지(롤백 자산)"
        );
    }

    #[test]
    fn marker_prevents_second_migration() {
        let t = TempPaths::new("marker");
        write_legacy(&t.paths, r#"{"font_paths":["/a.ttf"]}"#);
        assert_eq!(
            load_preferences_with_report(&t.paths).migration,
            MigrationOutcome::Migrated
        );

        // 구 파일을 바꿔도 재이전하지 않는다(1회 규칙).
        write_legacy(&t.paths, r#"{"font_paths":["/b.ttf"]}"#);
        let second = load_preferences_with_report(&t.paths);
        assert_eq!(second.migration, MigrationOutcome::NotNeeded);
        assert_eq!(second.prefs.font_paths, vec!["/a.ttf".to_string()]);
    }

    #[test]
    fn broken_legacy_json_is_not_migrated_and_new_path_untouched() {
        let t = TempPaths::new("broken");
        write_legacy(&t.paths, "{ this is not json");

        let loaded = load_preferences_with_report(&t.paths);
        assert!(
            matches!(loaded.migration, MigrationOutcome::Failed(_)),
            "깨진 구 설정은 실패로 보고되어야 한다"
        );
        assert!(
            !t.paths.prefs_path().exists(),
            "실패 시 신 경로를 기본값으로 덮어쓰지 않는다"
        );
        assert!(t.paths.legacy_prefs_path().exists(), "구 파일 유지");
    }

    #[test]
    fn existing_new_prefs_win_over_legacy() {
        let t = TempPaths::new("precedence");
        save_preferences_to(
            &t.paths,
            &Preferences {
                font_paths: vec!["/new.ttf".to_string()],
                table_edit_mode: TableEditMode::Text,
                language: Locale::Ko,
            },
        );
        write_legacy(&t.paths, r#"{"font_paths":["/old.ttf"]}"#);

        let loaded = load_preferences_with_report(&t.paths);
        assert_eq!(loaded.migration, MigrationOutcome::NotNeeded);
        assert_eq!(loaded.prefs.font_paths, vec!["/new.ttf".to_string()]);
        assert_eq!(loaded.prefs.table_edit_mode, TableEditMode::Text);
        // Why: 신 경로 설정이 정본이면 마이그레이션 경로를 타지 않는다 —
        //      읽기 경로에 표식 생성 같은 부수효과를 두지 않는다(구 파일도 그대로 보존).
        assert!(
            !t.paths.migration_marker_path().exists(),
            "이전을 수행하지 않았으므로 표식을 만들지 않는다"
        );
        assert!(t.paths.legacy_prefs_path().exists(), "구 파일 무손상");

        // 반복 로드에서도 동일 결과(구 파일이 정본을 덮어쓰지 않는다).
        let again = load_preferences_with_report(&t.paths);
        assert_eq!(again.prefs.font_paths, vec!["/new.ttf".to_string()]);
    }

    // ── Slint 인덱스 매핑 (S7-5a) ────────────────────────────────

    #[test]
    fn table_edit_mode_index_roundtrip() {
        // Why: 시작 시퀀스·설정 화면 재로드·모드 변경 콜백이 모두 이 매핑 하나를 쓴다.
        for mode in [
            TableEditMode::Wysiwyg,
            TableEditMode::Hybrid,
            TableEditMode::Text,
        ] {
            assert_eq!(TableEditMode::from_index(mode.to_index()), mode);
        }
        assert_eq!(TableEditMode::Wysiwyg.to_index(), 0);
        assert_eq!(TableEditMode::Hybrid.to_index(), 1);
        assert_eq!(TableEditMode::Text.to_index(), 2);
    }

    #[test]
    fn out_of_range_index_falls_back_to_default() {
        // Why: Slint 속성이 오염돼도 설정 화면이 빈 상태로 남지 않아야 한다.
        assert_eq!(TableEditMode::from_index(-1), TableEditMode::Wysiwyg);
        assert_eq!(TableEditMode::from_index(3), TableEditMode::Wysiwyg);
        assert_eq!(TableEditMode::from_index(99), TableEditMode::Wysiwyg);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let t = TempPaths::new("roundtrip");
        let prefs = Preferences {
            font_paths: vec!["/x.ttf".to_string(), "/y.ttf".to_string()],
            table_edit_mode: TableEditMode::Hybrid,
            language: Locale::En,
        };
        save_preferences_to(&t.paths, &prefs);

        let loaded = load_preferences_with_report(&t.paths);
        assert_eq!(loaded.prefs.font_paths, prefs.font_paths);
        assert_eq!(loaded.prefs.table_edit_mode, prefs.table_edit_mode);
        assert_eq!(
            loaded.prefs.language,
            Locale::En,
            "로케일도 저장·복원 대상이다"
        );
    }

    #[test]
    fn missing_language_field_defaults_to_ko() {
        // Why: S7 이 쓴 설정 파일에는 language 키가 없다 — 기본 ko 로 읽혀야 한다(마이그레이션 불필요).
        let prefs: Preferences = serde_json::from_str(r#"{"font_paths":[]}"#).unwrap();
        assert_eq!(prefs.language, Locale::Ko);
    }
}
