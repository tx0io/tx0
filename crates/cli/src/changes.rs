//! Which findings are new since a revision.
//!
//! A finding is new when its file changed since the revision and no changed file had a
//! finding with the same rule and identity at the revision. Identities leave out positions
//! and formatting, so code that was moved, reindented or reformatted keeps its findings
//! out of the report, and a change that causes a finding on an unchanged line, such as
//! code made unreachable, puts it in. The files at the revision are read with one `git
//! cat-file --batch` and checked through the cache, so a second run costs lookups.
//!
//! The changes come from the installed `git`: `git diff` against the revision for tracked
//! files, and the untracked files that are not ignored, which are new throughout.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use tx0_diagnostics::Finding;
use tx0_fingerprint::Fingerprint;
use tx0_rule::SUPPRESSION_RULE;

use crate::check::Tree;

/// The tree of a repository with no commits.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// What the changed files were at a revision.
#[derive(Clone, Debug, Default)]
pub(crate) struct Base {
    changed: BTreeSet<String>,
    known: BTreeSet<(String, Fingerprint)>,
    /// Problems with suppressions are compared by what they say: their identity depends on
    /// where they are.
    problems: BTreeSet<String>,
}

impl Base {
    pub(crate) fn is_new(&self, finding: &Finding) -> bool {
        self.changed.contains(&finding.path)
            && if finding.rule == SUPPRESSION_RULE {
                !self.problems.contains(&finding.message)
            } else {
                !self.known.contains(&(finding.rule.clone(), finding.identity))
            }
    }
}

/// The base of the changes in the work tree since `revision`. With `head`, a repository
/// without commits counts as changed throughout.
pub(crate) fn since(tree: &Tree<'_>, revision: &str, head: bool) -> Result<Base, String> {
    let root = &tree.root;
    let revision = if head && git(root, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]).is_err() {
        // Fails the same way as any revision outside a repository.
        git(root, &["rev-parse", "--git-dir"])?;
        EMPTY_TREE
    } else {
        revision
    };
    let diff = git(root, &["diff", "--name-only", "-z", "--no-renames", "--relative", revision, "--"])?;
    let mut changed: BTreeSet<String> =
        diff.split('\0').filter(|p| !p.is_empty()).map(str::to_owned).collect();
    let untracked = git(root, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    let tracked: Vec<String> = changed.iter().cloned().collect();
    changed.extend(untracked.split('\0').filter(|p| !p.is_empty()).map(str::to_owned));
    let mut base = of_files(tree, revision, &tracked)?;
    base.changed = changed;
    Ok(base)
}

/// The base of `files` at the last commit, for checking files after an edit. Outside a
/// repository, or before the first commit, every finding of the files is new.
pub(crate) fn at_head(tree: &Tree<'_>, files: &[String]) -> Base {
    let mut base = git(&tree.root, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])
        .ok()
        .and_then(|_| of_files(tree, "HEAD", files).ok())
        .unwrap_or_default();
    base.changed = files.iter().cloned().collect();
    base
}

/// The findings of `files` as they were at `revision`.
fn of_files(tree: &Tree<'_>, revision: &str, files: &[String]) -> Result<Base, String> {
    let checked: Vec<&String> =
        files.iter().filter(|path| tree.checker.packs().iter().any(|pack| pack.handles(path))).collect();
    let mut base = Base::default();
    for (path, text) in contents_at(&tree.root, revision, &checked)? {
        let Some(report) = tree.check_text(&path, &text) else { continue };
        base.known.extend(report.findings.iter().map(|f| (f.rule.clone(), f.identity)));
        base.problems.extend(report.problems.into_iter().map(|f| f.message));
    }
    tree.sync();
    Ok(base)
}

/// The contents of `paths` (relative to `root`) at `revision`, for those that existed then
/// and are text.
fn contents_at(root: &Path, revision: &str, paths: &[&String]) -> Result<BTreeMap<String, String>, String> {
    let paths: Vec<&String> = paths.iter().copied().filter(|p| !p.contains(['\n', '\r'])).collect();
    if paths.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut input = String::new();
    for path in &paths {
        let _ = writeln!(input, "{revision}:./{path}");
    }
    let output = run_git(root, &["cat-file", "--batch"], Some(input.as_bytes()))?;
    let mut contents = BTreeMap::new();
    let mut rest = output.as_slice();
    for path in paths {
        let Some(end) = rest.iter().position(|b| *b == b'\n') else { break };
        let header = String::from_utf8_lossy(&rest[..end]).into_owned();
        rest = &rest[end + 1..];
        if header.ends_with(" missing") || header.ends_with(" ambiguous") {
            continue;
        }
        let size: usize = header
            .rsplit(' ')
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or("unexpected output of git cat-file")?;
        let Some(blob) = rest.get(..size) else { break };
        if header.split(' ').nth(1) == Some("blob")
            && let Ok(text) = std::str::from_utf8(blob)
        {
            contents.insert(path.clone(), text.to_owned());
        }
        rest = rest.get(size + 1..).unwrap_or_default();
    }
    Ok(contents)
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    String::from_utf8(run_git(root, args, None)?)
        .map_err(|_| "git printed a path that is not UTF-8".to_owned())
}

fn run_git(root: &Path, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let mut child = Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run git: {e}"))?;
    let writer = input.map(|input| {
        let mut stdin = child.stdin.take().expect("stdin is piped");
        let input = input.to_vec();
        std::thread::spawn(move || {
            let _ = stdin.write_all(&input);
        })
    });
    let output = child.wait_with_output().map_err(|e| format!("cannot run git: {e}"))?;
    if let Some(writer) = writer {
        let _ = writer.join();
    }
    if !output.status.success() {
        return Err(format!("git {}: {}", args[0], String::from_utf8_lossy(&output.stderr).trim()));
    }
    Ok(output.stdout)
}
