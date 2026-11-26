//! `CPython` as the reference: whether its parser, through `ast.parse`, accepts a source.
//!
//! `CPython` is asked once per batch, with a file that lists the sources. Sources it reads
//! in an encoding other than UTF-8, because of a coding declaration, are skipped, and so
//! are sources it fails on internally rather than with a `SyntaxError`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Checks each listed file with `ast.parse` and prints one verdict per line.
const ORACLE: &str = r#"
import ast, re, sys, warnings
warnings.simplefilter("ignore")
if sys.version_info < (3, 14):
    sys.exit(3)
cookie = re.compile(rb"^[ \t\f]*#.*?coding[:=][ \t]*([-\w.]+)")
for path in open(sys.argv[1], encoding="utf-8").read().splitlines():
    with open(path, "rb") as file:
        data = file.read()
    lines = data.removeprefix(b"\xef\xbb\xbf").split(b"\n", 2)[:2]
    found = [m.group(1).lower() for m in map(cookie.match, lines) if m]
    if found and found[0] != b"utf-8":
        print("skip\tdeclares the encoding " + found[0].decode("ascii", "replace"))
        continue
    try:
        ast.parse(data)
        print("accept")
    except SyntaxError as error:
        print("reject\t" + str(error.msg).replace("\n", " "))
    except (ValueError, MemoryError, RecursionError) as error:
        print("skip\tCPython fails with " + type(error).__name__)
"#;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Accept,
    Reject(String),
    Skip(String),
}

/// Whether `CPython` rejects a source for a reason that is known not to be checked here:
/// the names in `\N{...}` escapes, which would need the Unicode name table.
pub(crate) fn known_gap(message: &str) -> bool {
    message.contains("unknown Unicode character name")
}

/// `CPython`'s verdicts on the files, in order, or `None` if no `python3` of version 3.14
/// or later can be run.
pub(crate) fn verdicts(paths: &[PathBuf], scratch: &Path) -> Option<Vec<Verdict>> {
    let list = scratch.join("sources.txt");
    let names: Vec<String> = paths.iter().map(|path| path.to_string_lossy().into_owned()).collect();
    fs::write(&list, names.join("\n")).expect("write the list of sources");
    let output = Command::new("python3").arg("-I").arg("-c").arg(ORACLE).arg(&list).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).expect("verdicts are UTF-8");
    let verdicts: Vec<Verdict> = text
        .lines()
        .map(|line| match line.split_once('\t') {
            Some(("reject", message)) => Verdict::Reject(message.to_owned()),
            Some((_, reason)) => Verdict::Skip(reason.to_owned()),
            None => Verdict::Accept,
        })
        .collect();
    assert_eq!(verdicts.len(), paths.len(), "one verdict per source");
    Some(verdicts)
}

/// Writes the sources into numbered files in `scratch` and returns `CPython`'s verdicts.
pub(crate) fn verdicts_on(sources: &[Vec<u8>], scratch: &Path) -> Option<Vec<Verdict>> {
    let paths: Vec<PathBuf> = sources
        .iter()
        .enumerate()
        .map(|(index, source)| {
            let path = scratch.join(format!("{index}.py"));
            fs::write(&path, source).expect("write a source");
            path
        })
        .collect();
    verdicts(&paths, scratch)
}
