//! Binary entry point for `skill-portability` (`sp`).

use std::io::Write;
use std::process::ExitCode;

use skill_portability::run_cli;

fn run_app<I, S>(args: I) -> ExitCode
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let (code, stdout, stderr) = run_cli(args);
    if !stdout.is_empty() {
        let _ = std::io::stdout().write_all(stdout.as_bytes());
    }
    if !stderr.is_empty() {
        let _ = std::io::stderr().write_all(stderr.as_bytes());
    }
    let code_u8 = u8::try_from(code).unwrap_or(2);
    ExitCode::from(code_u8)
}

fn main() -> ExitCode {
    run_app(std::env::args().skip(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_main_runs_matrix() {
        let code = run_app(["matrix", "--format", "json"]);
        assert_eq!(code, ExitCode::SUCCESS);
    }
}
