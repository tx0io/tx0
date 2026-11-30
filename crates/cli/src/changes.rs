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
//! files, and the untracked files that are not ignored, which are new throughout. The two
//! git processes run side by side, before anything is checked, so that only the changed
//! files need to be read.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use tx0_diagnostics::Finding;
use tx0_fingerprint::Fingerprint;
use tx0_rule::{FileReport, SUPPRESSION_RULE};

use crate::check::Tree;
use crate::session::{FileBase, Source};

/// The tree of a repository with no commits.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// What the changed files were at a revision.
#[derive(Clone, Debug, Default)]
pub(crate) struct Base {
    changed: BTreeSet<String>,
    /// The rules of the findings of each identity.
    known: BTreeMap<Fingerprint, BTreeSet<String>>,
    /// Problems with suppressions are compared by what they say: their identity depends on
    /// where they are.
    problems: BTreeSet<String>,
}

impl Base {
    /// The files that changed since the revision, tracked or not.
    pub(crate) fn changed(&self) -> &BTreeSet<String> {
        &self.changed
    }

    pub(crate) fn is_new(&self, finding: &Finding) -> bool {
        self.changed.contains(&finding.path)
            && if finding.rule == SUPPRESSION_RULE {
                !self.problems.contains(&finding.message)
            } else {
                !self.known.get(&finding.identity).is_some_and(|rules| rules.contains(&finding.rule))
            }
    }
}

/// The base of the changes in the work tree since `revision`. With `head`, a repository
/// without commits counts as changed throughout.
pub(crate) fn since(tree: &Tree<'_>, revision: &str, head: bool) -> Result<Base, String> {
    let changed = Pending::start(&tree.root, revision, head)?.finish()?;
    base(tree, changed)
}

/// The files changed since a revision, while git is still listing them.
pub(crate) struct Pending {
    root: PathBuf,
    revision: String,
    head: bool,
    diff: Child,
    untracked: Child,
}

/// The files changed since a revision.
pub(crate) struct Changed {
    revision: String,
    tracked: Vec<String>,
    all: BTreeSet<String>,
}

impl Changed {
    pub(crate) fn all(&self) -> &BTreeSet<String> {
        &self.all
    }
}

impl Pending {
    /// Starts listing the files changed since `revision`; [`Pending::finish`] collects them.
    pub(crate) fn start(root: &Path, revision: &str, head: bool) -> Result<Self, String> {
        Ok(Self {
            root: root.to_owned(),
            revision: revision.to_owned(),
            head,
            diff: spawn(root, &diff_args(revision), false)?,
            untracked: spawn(root, &UNTRACKED, false)?,
        })
    }

    pub(crate) fn finish(self) -> Result<Changed, String> {
        let mut revision = self.revision;
        let diff = wait(self.diff, &diff_args(&revision));
        let untracked = wait(self.untracked, &UNTRACKED);
        let diff = match diff {
            Ok(diff) => diff,
            // Before the first commit there is no HEAD, and everything is changed. Asking only
            // when the diff failed saves a git process in the common case.
            Err(error) => {
                if !self.head
                    || git(&self.root, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]).is_ok()
                {
                    return Err(error);
                }
                // Fails the same way as any revision outside a repository.
                git(&self.root, &["rev-parse", "--git-dir"])?;
                EMPTY_TREE.clone_into(&mut revision);
                run_git(&self.root, &diff_args(&revision), None)?
            }
        };
        let diff = text(diff)?;
        let untracked = text(untracked?)?;
        let tracked: Vec<String> = diff.split('\0').filter(|p| !p.is_empty()).map(str::to_owned).collect();
        let mut all: BTreeSet<String> = tracked.iter().cloned().collect();
        all.extend(untracked.split('\0').filter(|p| !p.is_empty()).map(str::to_owned));
        Ok(Changed { revision, tracked, all })
    }
}

const UNTRACKED: [&str; 4] = ["ls-files", "--others", "--exclude-standard", "-z"];

fn diff_args(revision: &str) -> [&str; 7] {
    ["diff", "--name-only", "-z", "--no-renames", "--relative", revision, "--"]
}

/// The base of the changed files: their findings at the revision.
pub(crate) fn base(tree: &Tree<'_>, changed: Changed) -> Result<Base, String> {
    let mut base = of_files(tree, &changed.revision, &changed.tracked)?;
    base.changed = changed.all;
    Ok(base)
}

/// The commit the work tree is at.
pub(crate) fn head(root: &Path) -> Result<String, String> {
    Ok(git(root, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])?.trim().to_owned())
}

/// The bases of `files` at `revision`, for reporting what an agent introduced: the findings
/// of each file as it was then, or an empty base for a file that did not exist then. Outside
/// a repository every file has an empty base.
pub(crate) fn bases_at(tree: &Tree<'_>, revision: &str, files: &[String]) -> BTreeMap<String, FileBase> {
    let refs: Vec<&String> = files.iter().collect();
    let contents = contents_at(&tree.root, revision, &refs).unwrap_or_default();
    let texts: Vec<(&str, &str)> = contents.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    let mut reports: BTreeMap<&str, Option<FileReport>> =
        texts.iter().map(|(p, _)| *p).zip(tree.check_texts(&texts)).collect();
    let mut bases = BTreeMap::new();
    for path in files {
        let base = match contents.get(path) {
            Some(text) => {
                let report = reports.remove(path.as_str()).flatten();
                FileBase::of(tx0_check::content_fingerprint(text.as_bytes()), Source::Head, report.as_ref())
            }
            None => FileBase::absent(),
        };
        bases.insert(path.clone(), base);
    }
    tree.sync();
    bases
}

/// Files at most that [`same_name`] gives.
const SAME_NAME: usize = 3;

/// The files git tracks that have the name of `path` (relative to `root`) in other
/// directories: where a file the agent creates may have been moved from, by writing it anew
/// and removing the old one. A few at most; none outside a repository.
pub(crate) fn same_name(root: &Path, path: &str) -> Vec<String> {
    let name = path.rsplit('/').next().unwrap_or(path);
    // Glob characters in the name would widen the search; such a file is not looked for.
    if name.is_empty() || name.contains(['*', '?', '[', '\\']) {
        return Vec::new();
    }
    let spec = format!(":(glob)**/{name}");
    let Ok(listed) = run_git(root, &["ls-files", "-z", "--", &spec], None) else { return Vec::new() };
    let Ok(listed) = text(listed) else { return Vec::new() };
    listed.split('\0').filter(|p| !p.is_empty() && *p != path).take(SAME_NAME).map(str::to_owned).collect()
}

/// The findings of `files` as they were at `revision`.
fn of_files(tree: &Tree<'_>, revision: &str, files: &[String]) -> Result<Base, String> {
    let checked: Vec<&String> = files.iter().filter(|path| tree.checker.handles(path)).collect();
    let mut base = Base::default();
    let contents = contents_at(&tree.root, revision, &checked)?;
    let texts: Vec<(&str, &str)> = contents.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    for report in tree.check_texts(&texts) {
        let Some(report) = report else { continue };
        for f in &report.findings {
            let rules = base.known.entry(f.identity).or_default();
            if !rules.contains(&f.rule) {
                rules.insert(f.rule.clone());
            }
        }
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

pub(crate) fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    text(run_git(root, args, None)?)
}

fn text(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes).map_err(|_| "git printed a path that is not UTF-8".to_owned())
}

fn spawn(root: &Path, args: &[&str], input: bool) -> Result<Child, String> {
    Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(if input { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run git: {e}"))
}

fn wait(child: Child, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = child.wait_with_output().map_err(|e| format!("cannot run git: {e}"))?;
    if !output.status.success() {
        return Err(format!("git {}: {}", args[0], String::from_utf8_lossy(&output.stderr).trim()));
    }
    Ok(output.stdout)
}

fn run_git(root: &Path, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let mut child = spawn(root, args, input.is_some())?;
    let writer = input.map(|input| {
        let mut stdin = child.stdin.take().expect("stdin is piped");
        let input = input.to_vec();
        std::thread::spawn(move || {
            // A command that exits before it has read everything says why in its output and
            // status, which `wait` reports.
            let _ = stdin.write_all(&input);
        })
    });
    let output = wait(child, args);
    if let Some(writer) = writer {
        // The writer only writes; how the command went is in `output`.
        let _ = writer.join();
    }
    output
}
