//! CLI 계약 — 초기 문서 인자 · `--version` · `--help` (배포 파이프라인 P0-1).
//!
//! # 왜 순수 함수인가
//!
//! OS 파일 연결(데스크톱 `.desktop` 의 `%F`, Windows 레지스트리, macOS
//! `CFBundleDocumentTypes`)이 프로세스에 넘기는 것은 **인자 목록뿐**이다. 그 해석을
//! 프로세스·GUI 없이 테스트로 고정해 두면 패키징 산출물 3종이 같은 계약 위에서 동작한다.
//!
//! # 계약
//!
//! - `pgml_editor [FILE]` — FILE 이 있으면 그 문서로 시작한다.
//! - `-h` / `--help` — 사용법을 출력하고 종료(코드 0).
//! - `-V` / `--version` — 버전을 출력하고 종료(코드 0).
//! - 모르는 옵션 — 오류(종료 코드 2). 조용히 무시하지 않는다.

use std::path::PathBuf;

/// CLI 가 요청한 동작.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    /// GUI 실행 — 선택적 초기 문서.
    Run { initial_file: Option<PathBuf> },
    /// `--version`.
    Version,
    /// `--help`.
    Help,
}

/// CLI 해석 실패 — 표면이 사용법과 함께 stderr 로 보고한다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    /// `-` 로 시작하지만 계약에 없는 옵션.
    UnknownFlag(String),
}

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownFlag(flag) => write!(f, "알 수 없는 옵션: {flag}"),
        }
    }
}

impl std::error::Error for CliError {}

/// 인자 목록(프로그램명 제외)을 해석한다.
pub fn parse<I, S>(args: I) -> Result<CliCommand, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut initial_file: Option<PathBuf> = None;
    // Why 리터럴 모드: `--` 뒤의 인자는 옵션으로 해석하지 않는다(파일명이 `-` 로 시작할 수 있다).
    let mut literal = false;

    for arg in args {
        let arg = arg.as_ref();
        if literal {
            take_positional(&mut initial_file, arg);
            continue;
        }
        match arg {
            "--" => literal = true,
            "-h" | "--help" => return Ok(CliCommand::Help),
            "-V" | "--version" => return Ok(CliCommand::Version),
            // Why `-` 단독은 옵션이 아니라 경로다(관례상 stdin 이지만 여기선 파일명으로 취급).
            _ if arg.starts_with('-') && arg.len() > 1 => {
                return Err(CliError::UnknownFlag(arg.to_string()));
            }
            _ => take_positional(&mut initial_file, arg),
        }
    }

    Ok(CliCommand::Run { initial_file })
}

/// 첫 위치 인자만 초기 문서로 채택한다.
///
/// Why 첫 개만: 다중 문서 UI 가 아직 없다. 두 번째 이후를 조용히 무시하되 첫 문서는 연다.
fn take_positional(slot: &mut Option<PathBuf>, arg: &str) {
    if slot.is_none() {
        *slot = Some(PathBuf::from(arg));
    }
}

/// `--version` 출력 1줄 — 버전의 정본은 워크스페이스 패키지 버전이다.
pub fn version_line() -> String {
    format!("PGML Editor {}", env!("CARGO_PKG_VERSION"))
}

/// About 표시용 짧은 버전 표기.
pub fn version_label() -> String {
    format!("v{}", env!("CARGO_PKG_VERSION"))
}

/// `--help` 출력 본문.
///
/// Why 설치명(`pgml-editor`)인가: 배포 패키지가 설치하는 실행 파일 이름이 정본이다
/// (Debian 관례상 하이픈). 사용자가 실제로 치는 이름과 사용법이 어긋나면 안 된다.
pub fn help_text() -> String {
    format!(
        "{}\n\nUSAGE:\n    pgml-editor [OPTIONS] [FILE]\n\nARGS:\n    <FILE>    열 문서 경로 (.pgml). 생략하면 시작 문서로 실행\n\nOPTIONS:\n    -h, --help       이 도움말을 출력\n    -V, --version    버전을 출력\n    --               이후 인자를 옵션으로 해석하지 않음\n",
        version_line()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_args_runs_without_initial_file() {
        assert_eq!(
            parse(Vec::<&str>::new()),
            Ok(CliCommand::Run { initial_file: None })
        );
    }

    #[test]
    fn single_positional_becomes_initial_file() {
        assert_eq!(
            parse(["docs/a.pgml"]),
            Ok(CliCommand::Run {
                initial_file: Some(PathBuf::from("docs/a.pgml"))
            })
        );
    }

    #[test]
    fn first_positional_wins_and_extras_are_ignored() {
        // Why: 파일 관리자가 여러 파일을 넘길 수 있다 — 첫 문서는 반드시 열려야 한다.
        assert_eq!(
            parse(["first.pgml", "second.pgml"]),
            Ok(CliCommand::Run {
                initial_file: Some(PathBuf::from("first.pgml"))
            })
        );
    }

    #[test]
    fn help_flags_return_help() {
        assert_eq!(parse(["-h"]), Ok(CliCommand::Help));
        assert_eq!(parse(["--help"]), Ok(CliCommand::Help));
    }

    #[test]
    fn version_flags_return_version() {
        assert_eq!(parse(["-V"]), Ok(CliCommand::Version));
        assert_eq!(parse(["--version"]), Ok(CliCommand::Version));
    }

    #[test]
    fn unknown_flag_is_an_error_not_silently_ignored() {
        // Why: 오타 옵션을 조용히 넘기면 사용자는 "왜 파일이 안 열리는지" 알 수 없다.
        assert_eq!(
            parse(["--nope"]),
            Err(CliError::UnknownFlag("--nope".to_string()))
        );
    }

    #[test]
    fn double_dash_makes_following_args_literal() {
        assert_eq!(
            parse(["--", "-dash-file.pgml"]),
            Ok(CliCommand::Run {
                initial_file: Some(PathBuf::from("-dash-file.pgml"))
            })
        );
    }

    #[test]
    fn version_line_carries_package_version() {
        assert!(
            version_line().contains(env!("CARGO_PKG_VERSION")),
            "버전 문자열은 패키지 버전에서 파생되어야 한다"
        );
        assert!(version_label().starts_with('v'));
    }

    #[test]
    fn help_text_documents_usage_and_file_argument() {
        let help = help_text();
        assert!(help.contains("USAGE"), "사용법 절이 있어야 한다");
        assert!(
            help.contains("[FILE]"),
            "파일 인자 계약이 문서화되어야 한다"
        );
        assert!(help.contains("--version"), "버전 옵션이 문서화되어야 한다");
    }
}
