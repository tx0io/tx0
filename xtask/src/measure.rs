//! Measuring a command through a small helper process.
//!
//! On Linux the peak memory that `wait4` reports for a child is at least the peak of the
//! process that started it: the child is spawned with `vfork`, and `exec` carries the old
//! address space's high-water mark into the child's account. A benchmark that starts tools
//! from a process that once held 30 MiB reports 30 MiB for every tool that stays below.
//! So commands are started by a fresh copy of xtask (`xtask __measure PROGRAM ARGS...`),
//! whose own peak is a few MiB, and which prints what the command used as one line.

use std::io;
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;

use tx0_sys::process::{Usage, run};

/// The argument that makes xtask the helper.
pub(crate) const HELPER: &str = "__measure";

/// Runs `command` (program, arguments, directory and environment) through the helper. Its
/// standard streams are not kept.
pub(crate) fn measure(command: &Command) -> io::Result<Usage> {
    let mut helper = Command::new(std::env::current_exe()?);
    helper.arg(HELPER).arg(command.get_program()).args(command.get_args());
    if let Some(dir) = command.get_current_dir() {
        helper.current_dir(dir);
    }
    for (key, value) in command.get_envs() {
        match value {
            Some(value) => helper.env(key, value),
            None => helper.env_remove(key),
        };
    }
    let output = helper.stdin(Stdio::null()).stderr(Stdio::inherit()).output()?;
    let line = String::from_utf8_lossy(&output.stdout);
    parse(line.trim()).ok_or_else(|| io::Error::other(format!("the measuring helper failed: {line}")))
}

/// The helper: runs `args` and prints `<raw status> <wall ns> <user ns> <system ns> <peak>`,
/// with `-` for what the system does not report.
pub(crate) fn helper(args: &[String]) -> Vec<String> {
    let Some((program, rest)) = args.split_first() else { return vec!["nothing to measure".into()] };
    let usage = run(Command::new(program)
        .args(rest)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null()));
    match usage {
        Ok(usage) => {
            println!("{}", format(&usage));
            Vec::new()
        }
        Err(error) => vec![format!("cannot run {program}: {error}")],
    }
}

fn format(usage: &Usage) -> String {
    let nanos = |d: Option<Duration>| d.map_or_else(|| "-".into(), |d| d.as_nanos().to_string());
    format!(
        "{} {} {} {} {}",
        raw(usage.status),
        usage.wall.as_nanos(),
        nanos(usage.user),
        nanos(usage.system),
        usage.peak_rss.map_or_else(|| "-".into(), |b| b.to_string())
    )
}

fn parse(line: &str) -> Option<Usage> {
    let mut parts = line.split(' ');
    let status = from_raw(parts.next()?.parse().ok()?);
    let wall = Duration::from_nanos(parts.next()?.parse().ok()?);
    let mut optional = || parts.next().map(|p| p.parse::<u64>().ok());
    let (user, system, peak) = (optional()?, optional()?, optional()?);
    Some(Usage {
        status,
        wall,
        user: user.map(Duration::from_nanos),
        system: system.map(Duration::from_nanos),
        peak_rss: peak,
    })
}

#[cfg(unix)]
fn raw(status: ExitStatus) -> i64 {
    use std::os::unix::process::ExitStatusExt;
    i64::from(status.into_raw())
}

#[cfg(unix)]
fn from_raw(raw: i64) -> ExitStatus {
    use std::os::unix::process::ExitStatusExt;
    ExitStatus::from_raw(i32::try_from(raw).unwrap_or(i32::MAX))
}

#[cfg(windows)]
fn raw(status: ExitStatus) -> i64 {
    i64::from(status.code().unwrap_or(-1))
}

#[cfg(windows)]
fn from_raw(raw: i64) -> ExitStatus {
    use std::os::windows::process::ExitStatusExt;
    ExitStatus::from_raw(u32::try_from(raw).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{format, parse};

    #[test]
    fn reports_survive_the_line() {
        let line = "256 1500 1000 500 4096";
        let usage = parse(line).unwrap();
        assert_eq!(usage.status.code(), if cfg!(unix) { Some(1) } else { Some(256) });
        assert_eq!((usage.wall, usage.cpu()), (Duration::from_nanos(1500), Some(Duration::from_nanos(1500))));
        assert_eq!(usage.peak_rss, Some(4096));
        assert_eq!(format(&usage), line);
        let unknown = parse("0 7 - - -").unwrap();
        assert!(unknown.status.success() && unknown.cpu().is_none() && unknown.peak_rss.is_none());
        assert!(parse("").is_none());
        assert!(parse("0 1 2").is_none());
        assert!(parse("x 1 2 3 4").is_none());
    }
}
