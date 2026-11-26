//! The lines that changed since a revision, so that a check can report only on new code.
//!
//! The changes come from the installed `git`: `git diff` against the revision for tracked
//! files, and the untracked files that are not ignored, which count as changed throughout.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

/// Changed lines per file, one-based and inclusive. `None` means the whole file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Changes {
    files: BTreeMap<String, Option<Vec<(u32, u32)>>>,
}

impl Changes {
    /// Asks git what changed in the work tree at `root` since `revision`.
    pub(crate) fn since(root: &Path, revision: &str) -> Result<Self, String> {
        let diff = git(
            root,
            &[
                "diff",
                "--relative",
                "--no-ext-diff",
                "--no-color",
                "--unified=0",
                "--no-renames",
                revision,
                "--",
            ],
        )?;
        let mut changes = Self::from_diff(&diff);
        for path in git(root, &["ls-files", "--others", "--exclude-standard", "-z"])?.split('\0') {
            if !path.is_empty() {
                changes.files.insert(path.to_owned(), None);
            }
        }
        Ok(changes)
    }

    /// Reads the added lines out of a unified diff with no context lines.
    pub(crate) fn from_diff(diff: &str) -> Self {
        let mut files: BTreeMap<String, Option<Vec<(u32, u32)>>> = BTreeMap::new();
        let mut current: Option<String> = None;
        for line in diff.lines() {
            if let Some(path) = line.strip_prefix("+++ ") {
                current = path.strip_prefix("b/").map(str::to_owned);
            } else if let (Some(hunk), Some(path)) = (line.strip_prefix("@@ "), &current) {
                let entry = files.entry(path.clone()).or_insert_with(|| Some(Vec::new()));
                if let (Some(range), Some(ranges)) = (added_range(hunk), entry) {
                    ranges.push(range);
                }
            }
        }
        Self { files }
    }

    /// Whether the one-based `line` of `path` is new or changed.
    pub(crate) fn contains(&self, path: &str, line: u32) -> bool {
        match self.files.get(path) {
            Some(None) => true,
            Some(Some(ranges)) => ranges.iter().any(|(start, end)| (*start..=*end).contains(&line)),
            None => false,
        }
    }
}

/// The new-side range of a hunk header such as `-10,2 +12,3 @@`. A count of zero means
/// the hunk only removes lines and adds none.
fn added_range(hunk: &str) -> Option<(u32, u32)> {
    let new = hunk.split_whitespace().find(|part| part.starts_with('+'))?.strip_prefix('+')?;
    let (start, count) = match new.split_once(',') {
        Some((start, count)) => (start.parse::<u32>().ok()?, count.parse::<u32>().ok()?),
        None => (new.parse().ok()?, 1),
    };
    (count > 0).then(|| (start, start + count - 1))
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !output.status.success() {
        return Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim()));
    }
    String::from_utf8(output.stdout).map_err(|_| "git printed a path that is not UTF-8".to_owned())
}

#[cfg(test)]
mod tests {
    use super::Changes;

    #[test]
    fn hunks_become_line_ranges() {
        let diff = "\
diff --git a/a.go b/a.go
--- a/a.go
+++ b/a.go
@@ -3,0 +4,2 @@ func f() {
+x
+y
@@ -10 +12 @@
-old
+new
@@ -20,3 +21,0 @@
-gone
diff --git a/gone.go b/gone.go
--- a/gone.go
+++ /dev/null
@@ -1 +0,0 @@
-x
";
        let changes = Changes::from_diff(diff);
        assert!(!changes.contains("a.go", 3));
        assert!(changes.contains("a.go", 4) && changes.contains("a.go", 5));
        assert!(!changes.contains("a.go", 6));
        assert!(changes.contains("a.go", 12));
        assert!(!changes.contains("a.go", 21));
        assert!(!changes.contains("gone.go", 1));
        assert!(!changes.contains("other.go", 1));
    }
}
