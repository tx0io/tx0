//! Golden files.

use std::env;
use std::fmt::Write;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// Set to rewrite golden files instead of comparing with them.
const UPDATE: &str = "TX0_UPDATE_SNAPSHOTS";

/// Lines of unchanged text shown around each change in a difference.
const CONTEXT: usize = 3;

/// Above this many line pairs, a difference is shown as removal and addition of the whole
/// changed region instead of being computed line by line.
const DIFF_LIMIT: usize = 1 << 22;

/// Compares `actual` with the golden file `tests/snapshots/<name>.snap` of the crate under
/// test. With `TX0_UPDATE_SNAPSHOTS` set, writes `actual` to the file instead.
///
/// # Panics
///
/// When the file differs from `actual`, showing the difference, or does not exist; and when
/// `name` is not a relative path of segments made of ASCII letters, digits, `_` and `-`.
pub fn snapshot(name: &str, actual: &str) {
    let valid = name.split('/').all(|segment| {
        !segment.is_empty() && segment.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    });
    assert!(valid, "invalid snapshot name `{name}`");
    let root = env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set when run by cargo");
    let path = Path::new(&root).join("tests/snapshots").join(format!("{name}.snap"));
    snapshot_at(&path, actual, env::var_os(UPDATE).is_some());
}

/// Compares `actual` with the file at `path`, or writes it there if `update` is set.
///
/// # Panics
///
/// As [`snapshot`], and when the file cannot be read or written.
pub fn snapshot_at(path: &Path, actual: &str, update: bool) {
    let expected = match fs::read(path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => panic!("cannot read snapshot {}: {error}", path.display()),
    };
    if expected.as_deref() == Some(actual.as_bytes()) {
        return;
    }
    let shown = path.display();
    if update {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)
                .unwrap_or_else(|error| panic!("cannot create {}: {error}", dir.display()));
        }
        fs::write(path, actual).unwrap_or_else(|error| panic!("cannot write snapshot {shown}: {error}"));
        return;
    }
    match expected {
        None => panic!("snapshot {shown} does not exist; run with {UPDATE}=1 to create it"),
        Some(bytes) => panic!(
            "snapshot {shown} differs (- expected, + actual); run with {UPDATE}=1 to accept:\n{}",
            diff(&String::from_utf8_lossy(&bytes), actual)
        ),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Line<'a> {
    Same(&'a str),
    Removed(&'a str),
    Added(&'a str),
}

/// A line diff with a few lines of context around each change.
fn diff(expected: &str, actual: &str) -> String {
    let lines =
        diff_lines(&expected.split('\n').collect::<Vec<_>>(), &actual.split('\n').collect::<Vec<_>>());
    let near_change = |i: usize| {
        let window = &lines[i.saturating_sub(CONTEXT)..(i + CONTEXT + 1).min(lines.len())];
        window.iter().any(|line| !matches!(line, Line::Same(_)))
    };
    let mut out = String::new();
    let mut skipping = false;
    for (i, line) in lines.iter().enumerate() {
        let (mark, text) = match line {
            Line::Same(text) => (' ', text),
            Line::Removed(text) => ('-', text),
            Line::Added(text) => ('+', text),
        };
        if mark == ' ' && !near_change(i) {
            if !skipping {
                out.push_str("  ...\n");
            }
            skipping = true;
            continue;
        }
        skipping = false;
        let _ = writeln!(out, "{mark} {text}");
    }
    out
}

/// Longest common subsequence of lines, after setting aside the common prefix and suffix.
fn diff_lines<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<Line<'a>> {
    let prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let suffix = a[prefix..].iter().rev().zip(b[prefix..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (a_mid, b_mid) = (&a[prefix..a.len() - suffix], &b[prefix..b.len() - suffix]);
    let mut out: Vec<Line<'a>> = a[..prefix].iter().map(|line| Line::Same(line)).collect();
    if a_mid.len().saturating_mul(b_mid.len()) > DIFF_LIMIT {
        out.extend(a_mid.iter().map(|line| Line::Removed(line)));
        out.extend(b_mid.iter().map(|line| Line::Added(line)));
    } else {
        // common[i][j]: length of the longest common subsequence of a_mid[i..] and b_mid[j..].
        let width = b_mid.len() + 1;
        let mut common = vec![0u32; (a_mid.len() + 1) * width];
        for i in (0..a_mid.len()).rev() {
            for j in (0..b_mid.len()).rev() {
                common[i * width + j] = if a_mid[i] == b_mid[j] {
                    common[(i + 1) * width + j + 1] + 1
                } else {
                    common[(i + 1) * width + j].max(common[i * width + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < a_mid.len() || j < b_mid.len() {
            if i < a_mid.len() && j < b_mid.len() && a_mid[i] == b_mid[j] {
                out.push(Line::Same(a_mid[i]));
                (i, j) = (i + 1, j + 1);
            } else if j == b_mid.len()
                || (i < a_mid.len() && common[(i + 1) * width + j] >= common[i * width + j + 1])
            {
                out.push(Line::Removed(a_mid[i]));
                i += 1;
            } else {
                out.push(Line::Added(b_mid[j]));
                j += 1;
            }
        }
    }
    out.extend(a[a.len() - suffix..].iter().map(|line| Line::Same(line)));
    out
}
