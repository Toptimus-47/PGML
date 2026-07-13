use serde::{Serialize, Deserialize};
use std::path::Path;
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum TableEditMode {
    Wysiwyg,
    Hybrid,
    Text,
}

impl Default for TableEditMode {
    fn default() -> Self {
        Self::Wysiwyg
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preferences {
    pub font_paths: Vec<String>,
    #[serde(default)]
    pub table_edit_mode: TableEditMode,
}

const PREFS_DIR: &str = ".local_data";
const PREFS_FILE: &str = ".local_data/.preferences";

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

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos", target_os = "ios")))]
fn get_default_font_paths() -> Vec<String> {
    Vec::new()
}

pub fn load_preferences() -> Preferences {
    let path = Path::new(PREFS_FILE);
    if path.exists() {
        if let Ok(content) = fs::read_to_string(path) {
            if let Ok(prefs) = serde_json::from_str::<Preferences>(&content) {
                return prefs;
            }
        }
    }

    // 파일이 없거나 파싱 실패 시 기본값 생성 및 저장
    let prefs = Preferences {
        font_paths: get_default_font_paths(),
        table_edit_mode: TableEditMode::Wysiwyg,
    };
    save_preferences(&prefs);
    prefs
}

pub fn save_preferences(prefs: &Preferences) {
    let dir = Path::new(PREFS_DIR);
    if !dir.exists() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(content) = serde_json::to_string_pretty(prefs) {
        let _ = fs::write(PREFS_FILE, content);
    }
}
