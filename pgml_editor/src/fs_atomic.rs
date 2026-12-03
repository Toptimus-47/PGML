//! 원자적 파일 쓰기 공용 헬퍼 — Sprint 7 `S7-4a`(자동 저장) 착수 시 추출.
//!
//! Why: 같은 규칙(부모 디렉터리 생성 → 같은 디렉터리 임시 파일 → `rename` 교체)이
//! [`crate::config`]·[`crate::handlers::file`] 에 이미 2벌 있었고 자동 저장이 세 번째
//! 소비자가 된다. 구현을 복제하면 한쪽만 고쳐져 "부분 기록으로 파일 손상" 결함이
//! 재발하므로 단일 구현으로 모은다(ADR-S7 R3·R5 의 중복 금지 원칙).
//!
//! 계약: ① 부모 디렉터리가 없으면 만든다 ② 실패 시 임시 파일을 남기지 않는다
//! ③ 교체는 `rename` 이므로 동일 파일시스템 안에서 원자적이다.

use std::fs;
use std::io;
use std::path::Path;

/// 내용을 임시 파일에 쓴 뒤 `rename` 으로 원자 교체한다.
pub(crate) fn write_atomic(path: &Path, content: &str) -> io::Result<()> {
    if let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let file_name = path
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or("pgml_tmp");
    // Why: 동일 디렉터리 내 임시 파일이어야 `rename` 이 원자적으로 동작한다(다른 FS 면 복사+삭제).
    let tmp = path.with_file_name(format!(".{}.tmp", file_name));
    fs::write(&tmp, content)?;
    if let Err(e) = fs::rename(&tmp, path) {
        // Why: 교체 실패 시 임시 파일이 남아 디렉터리를 오염시키지 않도록 정리 후 전파한다.
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::write_atomic;
    use std::path::PathBuf;

    /// 전역 규칙상 테스트 산출물은 `.local_data` 아래에만 만든다(config.rs 선례와 동일).
    fn unique_dir(label: &str) -> PathBuf {
        let dir = PathBuf::from(crate::paths::LEGACY_DATA_DIR)
            .join("s7_tests")
            .join(format!("fs_atomic_{}_{}", label, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn creates_missing_parent_directories() {
        let dir = unique_dir("mkdir");
        let target = dir.join("nested").join("file.txt");
        write_atomic(&target, "내용").expect("write");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "내용");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn leaves_no_temporary_file_behind() {
        let dir = unique_dir("no_tmp");
        let target = dir.join("file.txt");
        write_atomic(&target, "first").expect("write 1");
        write_atomic(&target, "second").expect("write 2");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "second");
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|name| name.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "임시 파일 잔존: {:?}", leftovers);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
