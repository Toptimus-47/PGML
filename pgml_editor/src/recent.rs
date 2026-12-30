//! 최근 문서 저장소 — Sprint 8 `S8-1` / ADR-S8 §2.1 (`D-S8-1=A`).
//!
//! # 왜 캐시 경로인가
//!
//! 최근 목록은 "세션 파생 데이터"다. 자동 저장(`AutosaveStore`)이 이미 캐시 경로를 쓰고 있고,
//! `.local_data` 는 S7 `D-S7-2=A` 로 **리포 내 개발·테스트 전용**으로 축소됐다. 사용자 상태를
//! `.local_data` 에 두면 실행 디렉터리마다 목록이 갈라지는 결함이 재발한다(ADR-S8 R3).
//!
//! # 실패 정책
//!
//! - 읽기 실패(파일 부재·파싱 오류) → **빈 목록**. 크래시 금지.
//! - 쓰기 실패 → `io::Result` 로 전파만 하고 **호출부가 무시**한다. 최근 목록 기록 실패가
//!   문서 열기/저장을 막으면 본말이 뒤집힌다(ADR-S8 §2.1).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::PgmlPaths;

/// 최근 목록 최대 보관 수 — 초과 시 오래된 것부터 제거한다(ADR-S8 §2.1).
pub const MAX_RECENT_ENTRIES: usize = 10;

/// 최근 문서 1건. 표시명은 저장하지 않는다 — UI 가 경로의 파일명에서 파생한다.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecentEntry {
    pub path: String,
    /// 기록 시각(ms). 정렬 키이며 표시용이 아니다.
    pub opened_at_ms: u64,
}

/// 최근 문서 저장소 — 경로 해석은 [`PgmlPaths`] 에 위임하고 여기서 문자열을 조립하지 않는다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentStore {
    path: PathBuf,
}

impl RecentStore {
    /// 파일 경로를 직접 주입해 저장소를 만든다(테스트·주입 지점).
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// 앱 경로 집합에서 저장소를 만든다 — 앱 코드는 항상 이 생성자를 쓴다(ADR-S8 `D-S8-1=A`).
    pub fn from_paths(paths: &PgmlPaths) -> Self {
        Self::new(paths.recent_path())
    }

    /// 저장 파일 경로(진단·테스트용).
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 목록을 읽는다. 깨진 파일·권한 오류는 **빈 목록**으로 폴백한다(크래시 금지).
    pub fn load(&self) -> Vec<RecentEntry> {
        let Ok(text) = fs::read_to_string(&self.path) else {
            return Vec::new();
        };
        match serde_json::from_str::<Vec<RecentEntry>>(&text) {
            // Why: 파일이 손으로 편집됐을 수 있다 — 읽을 때도 중복·상한을 다시 강제한다.
            Ok(entries) => normalize(entries),
            Err(_) => Vec::new(),
        }
    }

    /// 경로를 최상단에 기록한다(중복 병합 · 상한 적용).
    pub fn record(&self, path: &Path, now_ms: u64) -> io::Result<()> {
        let entries = merge_entry(self.load(), path, now_ms);
        let json = serde_json::to_string_pretty(&entries).map_err(io::Error::other)?;
        crate::fs_atomic::write_atomic(&self.path, &json)
    }

    /// 목록을 비운다 — 파일이 이미 없어도 성공한다(멱등).
    pub fn clear(&self) -> io::Result<()> {
        match fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
}

/// 중복 1건 병합 + 최신순 + 상한 — 읽기·쓰기 양쪽에서 같은 규칙을 강제한다.
fn normalize(entries: Vec<RecentEntry>) -> Vec<RecentEntry> {
    // Why: 빈 경로는 열 수 없다 — 표시만 되고 실패하는 항목을 만들지 않는다.
    let mut sorted: Vec<RecentEntry> = entries.into_iter().filter(|e| !e.path.is_empty()).collect();
    // Why Reverse: 최신순(내림차순)을 유지하되 rustc 1.101 의 clippy
    // `unnecessary_sort_by` 를 피한다 — 비교 클로저가 키 추출로 대체 가능하다.
    sorted.sort_by_key(|e| std::cmp::Reverse(e.opened_at_ms));

    let mut seen: Vec<String> = Vec::with_capacity(sorted.len());
    sorted.retain(|e| {
        if seen.contains(&e.path) {
            false
        } else {
            seen.push(e.path.clone());
            true
        }
    });
    sorted.truncate(MAX_RECENT_ENTRIES);
    sorted
}

/// `path` 를 최상단으로 올린 목록을 만든다 — 중복은 1건으로 병합하고 시각만 갱신한다.
fn merge_entry(existing: Vec<RecentEntry>, path: &Path, now_ms: u64) -> Vec<RecentEntry> {
    let key = path.display().to_string();
    let mut entries: Vec<RecentEntry> = existing.into_iter().filter(|e| e.path != key).collect();
    entries.insert(
        0,
        RecentEntry {
            path: key,
            opened_at_ms: now_ms,
        },
    );
    entries.truncate(MAX_RECENT_ENTRIES);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::LEGACY_DATA_DIR;

    /// 전역 규칙상 테스트 산출물은 `.local_data` 아래에만 만든다(config·fs_atomic 선례).
    struct TempRecent {
        root: PathBuf,
        store: RecentStore,
    }

    impl TempRecent {
        fn new(tag: &str) -> Self {
            let root = PathBuf::from(LEGACY_DATA_DIR)
                .join("s8_tests")
                .join(format!("recent_{}_{}", tag, std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let store = RecentStore::new(root.join("recent.json"));
            Self { root, store }
        }
    }

    impl Drop for TempRecent {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn record_then_load_returns_single_entry() {
        let t = TempRecent::new("single");
        t.store.record(Path::new("/docs/a.pgml"), 1_000).unwrap();

        let entries = t.store.load();
        assert_eq!(entries.len(), 1, "기록 1건이 1건으로 읽혀야 한다");
        assert_eq!(entries[0].path, "/docs/a.pgml");
        assert_eq!(entries[0].opened_at_ms, 1_000);
    }

    #[test]
    fn duplicate_path_merges_and_moves_to_top() {
        let t = TempRecent::new("dedupe");
        t.store.record(Path::new("/docs/a.pgml"), 1_000).unwrap();
        t.store.record(Path::new("/docs/b.pgml"), 2_000).unwrap();
        // 같은 파일을 다시 열면 목록은 2건 그대로, a 가 최상단 + 시각 갱신.
        t.store.record(Path::new("/docs/a.pgml"), 3_000).unwrap();

        let entries = t.store.load();
        assert_eq!(entries.len(), 2, "중복은 1건으로 병합되어야 한다");
        assert_eq!(entries[0].path, "/docs/a.pgml");
        assert_eq!(entries[0].opened_at_ms, 3_000, "시각이 갱신되어야 한다");
        assert_eq!(entries[1].path, "/docs/b.pgml");
    }

    #[test]
    fn keeps_at_most_ten_entries_evicting_oldest() {
        let t = TempRecent::new("cap");
        for i in 0..12u64 {
            t.store
                .record(Path::new(&format!("/docs/{i}.pgml")), 1_000 + i)
                .unwrap();
        }

        let entries = t.store.load();
        assert_eq!(entries.len(), MAX_RECENT_ENTRIES, "상한 10건 유지");
        assert_eq!(entries[0].path, "/docs/11.pgml", "최신이 최상단");
        assert!(
            entries.iter().all(|e| e.path != "/docs/0.pgml"),
            "가장 오래된 항목이 제거되어야 한다"
        );
    }

    #[test]
    fn missing_file_loads_empty() {
        let t = TempRecent::new("missing");
        assert!(t.store.load().is_empty(), "파일 부재는 빈 목록");
    }

    #[test]
    fn broken_json_loads_empty_instead_of_panicking() {
        let t = TempRecent::new("broken");
        fs::create_dir_all(&t.root).unwrap();
        fs::write(t.store.path(), "{ not json").unwrap();

        assert!(t.store.load().is_empty(), "깨진 파일은 빈 목록으로 폴백");
    }

    #[test]
    fn load_sorts_by_timestamp_desc_and_applies_cap() {
        let t = TempRecent::new("normalize");
        fs::create_dir_all(&t.root).unwrap();
        // 손으로 편집된 파일을 가정 — 정렬·중복·상한이 읽기에서 다시 강제되어야 한다.
        let mut raw = Vec::new();
        for i in 0..13u64 {
            raw.push(format!(
                "{{\"path\":\"/docs/{i}.pgml\",\"opened_at_ms\":{}}}",
                1_000 + i
            ));
        }
        raw.push("{\"path\":\"/docs/12.pgml\",\"opened_at_ms\":5000}".to_string());
        fs::write(t.store.path(), format!("[{}]", raw.join(","))).unwrap();

        let entries = t.store.load();
        assert_eq!(entries.len(), MAX_RECENT_ENTRIES);
        assert_eq!(entries[0].path, "/docs/12.pgml", "최신 시각이 최상단");
        assert_eq!(
            entries.iter().filter(|e| e.path == "/docs/12.pgml").count(),
            1,
            "중복 경로는 1건으로 병합"
        );
    }

    #[test]
    fn clear_is_idempotent() {
        let t = TempRecent::new("clear");
        t.store.record(Path::new("/docs/a.pgml"), 1_000).unwrap();

        t.store.clear().expect("첫 삭제는 성공");
        t.store.clear().expect("이미 없어도 성공(멱등)");
        assert!(t.store.load().is_empty());
    }
}
