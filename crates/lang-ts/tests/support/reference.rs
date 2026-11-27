//! The TypeScript compiler's parser as a reference, run through Node by
//! `tests/reference/parse.js`. Tests that use it skip when Node or the compiler is not
//! available; `TX0_TYPESCRIPT` names the directory of the `typescript` package if Node
//! cannot find it by itself.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What the reference parser said about one file.
#[derive(Clone, Debug)]
pub(crate) struct Verdict {
    pub(crate) rejected: bool,
    /// The first syntax error, if any.
    pub(crate) message: String,
}

/// The reference verdicts for `paths`, in order, or why they are not available.
pub(crate) fn verdicts(paths: &[PathBuf]) -> Result<Vec<Verdict>, String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reference/parse.js");
    let mut child = Command::new("node")
        .arg("--stack-size=8000")
        .arg(&script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot run node: {error}"))?;
    let mut input = String::new();
    for path in paths {
        input.push_str(&path.to_string_lossy());
        input.push('\n');
    }
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child.wait_with_output().map_err(|error| format!("node failed: {error}"))?;
    writer.join().expect("the writer thread finished").map_err(|error| format!("writing paths: {error}"))?;
    if !output.status.success() {
        return Err(format!("the reference parser failed:\n{}", String::from_utf8_lossy(&output.stderr)));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let verdicts: Vec<Verdict> = stdout
        .lines()
        .map(|line| {
            let mut fields = line.splitn(3, '\t');
            let rejected = fields.next() == Some("1");
            let message = fields.nth(1).unwrap_or_default().to_owned();
            Verdict { rejected, message }
        })
        .collect();
    if verdicts.len() != paths.len() {
        return Err(format!("{} verdicts for {} files", verdicts.len(), paths.len()));
    }
    Ok(verdicts)
}
