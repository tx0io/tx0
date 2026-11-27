//! The lines that are new since a revision, from `git diff`: what the gate and the
//! coverage report call new code. Untracked files that are not ignored are new throughout.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use tx0_quality::NewLines;

/// The tree of a repository with no commits.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// The new lines of the work tree at `root` since `revision`. With `head`, a repository
/// without commits is new throughout.
pub(crate) fn new_lines(root: &Path, revision: &str, head: bool) -> Result<NewLines, String> {
    let revision = if head && git(root, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]).is_err() {
        git(root, &["rev-parse", "--git-dir"])?;
        EMPTY_TREE
    } else {
        revision
    };
    let diff = git(
        root,
        &["diff", "-U0", "--no-color", "--no-ext-diff", "--no-renames", "--relative", revision, "--"],
    )?;
    let mut lines = parse_diff(&diff);
    let untracked = git(root, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    for path in untracked.split('\0').filter(|p| !p.is_empty()) {
        let Ok(text) = fs::read_to_string(root.join(path)) else { continue };
        let count = u32::try_from(text.lines().count()).unwrap_or(u32::MAX);
        if count > 0 {
            lines.insert(path.to_owned(), vec![(1, count)]);
        }
    }
    Ok(lines)
}

/// The added lines of a diff without context, by the path after the change.
pub(crate) fn parse_diff(diff: &str) -> NewLines {
    let mut out = NewLines::new();
    let mut current: Option<String> = None;
    for line in diff.lines() {
        if let Some(path) = line.strip_prefix("+++ ") {
            current = path.strip_prefix("b/").map(str::to_owned);
        } else if let (Some(hunk), Some(path)) = (line.strip_prefix("@@ "), &current) {
            // `@@ -a,b +c,d @@`: `d` lines from `c`; `d` is 1 when left out.
            let Some(added) = hunk.split(' ').find_map(|part| part.strip_prefix('+')) else { continue };
            let (start, count) = match added.split_once(',') {
                Some((start, count)) => (start.parse::<u32>(), count.parse::<u32>()),
                None => (added.parse::<u32>(), Ok(1)),
            };
            if let (Ok(start), Ok(count)) = (start, count)
                && count > 0
            {
                out.entry(path.clone()).or_default().push((start, start + count - 1));
            }
        }
    }
    out
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !output.status.success() {
        return Err(format!("git {}: {}", args[0], String::from_utf8_lossy(&output.stderr).trim()));
    }
    String::from_utf8(output.stdout).map_err(|_| "git printed a path that is not UTF-8".to_owned())
}

#[cfg(test)]
mod tests {
    use super::parse_diff;

    #[test]
    fn added_lines_come_from_hunk_headers() {
        let diff = "diff --git a/a.go b/a.go\n--- a/a.go\n+++ b/a.go\n@@ -3 +3,2 @@ func f() {\n-x\n+y\n+z\n@@ -10,2 +11,0 @@\n-gone\n-gone\n@@ -20 +20 @@\n-a\n+b\ndiff --git a/old.go b/old.go\n--- a/old.go\n+++ /dev/null\n@@ -1 +0,0 @@\n-x\n";
        let lines = parse_diff(diff);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines["a.go"], [(3, 4), (20, 20)]);
    }
}
