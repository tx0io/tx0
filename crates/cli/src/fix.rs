//! `tx0 fix`: applies fixes, all that are allowed or those of named findings.
//!
//! Fixes are applied in rounds, in memory. A fix that overlaps one already chosen in the
//! same file waits for the next round, when the changed text is checked again and the fix
//! computed anew. Files are written once at the end, so a dry run shows exactly what a real
//! run writes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::PathBuf;

use tx0_diagnostics::{Applicability, Edit, Finding, apply_edits, edit_hunks, unified_diff};
use tx0_fingerprint::Fingerprint;

use crate::check::{Tree, checker};
use crate::{Context, Error, Target};

const ROUNDS: usize = 4;

/// Lines of context in printed diffs, as `diff -u` uses.
const CONTEXT: usize = 3;

#[derive(Clone, Debug, Default)]
pub(crate) struct Options<'a> {
    pub(crate) unsafe_too: bool,
    pub(crate) dry_run: bool,
    pub(crate) diff: bool,
    /// Ids of the findings whose fixes to apply; all allowed fixes when empty.
    pub(crate) ids: Vec<&'a str>,
}

/// What a fix run changed or would change.
#[derive(Clone, Debug, Default)]
pub(crate) struct Fixed {
    /// Fixes applied per file.
    pub(crate) counts: BTreeMap<String, usize>,
    /// The texts before and after, for the files that changed.
    pub(crate) texts: BTreeMap<String, (String, String)>,
    /// Findings named by id whose fix was not applied, with the reason.
    pub(crate) skipped: Vec<(String, String)>,
    /// The ids of the named findings whose fix was applied.
    pub(crate) applied: Vec<String>,
}

impl Fixed {
    pub(crate) fn diff(&self) -> String {
        self.texts.iter().map(|(path, (old, new))| unified_diff(path, old, new, CONTEXT)).collect()
    }

    pub(crate) fn total(&self) -> usize {
        self.counts.values().sum()
    }
}

pub(crate) fn run(
    target: &Target,
    options: &Options<'_>,
    context: &Context,
    out: &mut dyn Write,
) -> Result<(), Error> {
    let checker = checker();
    let tree = Tree::open(&target.root, &checker, context, None)?;
    let fixed = compute(&tree, target, options)?;
    if !options.dry_run {
        write(&tree, &fixed)?;
    }
    let output = |e| Error::Io(PathBuf::from("<output>"), e);
    let mut report = String::new();
    for (path, count) in &fixed.counts {
        let verb = if options.dry_run { "would fix" } else { "fixed" };
        let _ = writeln!(report, "{verb} {count} in {path}");
    }
    for (id, reason) in &fixed.skipped {
        let _ = writeln!(report, "not fixed: {id}: {reason}");
    }
    let verb = if options.dry_run { "would be applied" } else { "applied" };
    let _ = writeln!(report, "{} fixes {verb} in {} files", fixed.total(), fixed.counts.len());
    if options.diff {
        // The diff alone on standard output, so it can be piped to `git apply`.
        out.write_all(fixed.diff().as_bytes()).map_err(output)?;
        eprint!("{report}");
    } else {
        out.write_all(report.as_bytes()).map_err(output)?;
    }
    if options.ids.len() == fixed.skipped.len() && !options.ids.is_empty() {
        return Err(Error::Invalid("no fix was applied".into()));
    }
    Ok(())
}

/// Writes the changed files.
pub(crate) fn write(tree: &Tree<'_>, fixed: &Fixed) -> Result<(), Error> {
    for (path, (_, new)) in &fixed.texts {
        let file = tree.root.join(path);
        fs::write(&file, new).map_err(|e| Error::Io(file.clone(), e))?;
    }
    Ok(())
}

/// The fixes of a run, applied in memory.
pub(crate) fn compute(tree: &Tree<'_>, target: &Target, options: &Options<'_>) -> Result<Fixed, Error> {
    let checked = tree.check(&target.scope)?;
    let mut fixed = Fixed::default();
    // Named findings, by path and identity, which survive the edits of other fixes.
    let mut named: BTreeMap<(String, Fingerprint), String> = BTreeMap::new();
    for id in &options.ids {
        let finding = &checked.all[checked.find(id)?];
        let id = checked.ids[checked.find(id)?].clone();
        match &finding.fix {
            None => fixed.skipped.push((id, "it has no fix; `tx0 explain` it to see what to do".into())),
            Some(fix) if fix.applicability == Applicability::Suggestion => {
                let diff = edit_hunks(&checked.text(&finding.path), &fix.edits, 0).unwrap_or_default();
                fixed.skipped.push((id, format!("its fix is a suggestion to complete by hand:\n{diff}")));
            }
            Some(_) => {
                named.insert((finding.path.clone(), finding.identity), id);
            }
        }
    }
    if !options.ids.is_empty() && named.is_empty() {
        return Ok(fixed);
    }
    let mut findings: BTreeMap<String, Vec<Finding>> = BTreeMap::new();
    for finding in &checked.all {
        findings.entry(finding.path.clone()).or_default().push(finding.clone());
    }
    // The texts of the files that have fixes; the others are never read.
    let mut texts: BTreeMap<String, String> = findings
        .iter()
        .filter(|(_, list)| list.iter().any(|f| f.fix.is_some()))
        .filter_map(|(path, _)| Some((path.clone(), fs::read_to_string(tree.root.join(path)).ok()?)))
        .collect();
    let mut done: BTreeSet<(String, Fingerprint)> = BTreeSet::new();
    for _ in 0..ROUNDS {
        let mut changed = Vec::new();
        for (path, list) in &findings {
            let Some(text) = texts.get(path) else { continue };
            let mut chosen: Vec<Edit> = Vec::new();
            let mut count = 0;
            for finding in list {
                let Some(fix) = &finding.fix else { continue };
                let key = (finding.path.clone(), finding.identity);
                let allowed = if options.ids.is_empty() {
                    match fix.applicability {
                        Applicability::Safe => true,
                        Applicability::Unsafe => options.unsafe_too,
                        Applicability::Suggestion => false,
                    }
                } else {
                    named.contains_key(&key) && !done.contains(&key)
                };
                if !allowed {
                    continue;
                }
                let mut candidate = chosen.clone();
                candidate.extend(fix.edits.iter().cloned());
                if apply_edits(text, &candidate).is_ok() {
                    chosen = candidate;
                    count += 1;
                    done.insert(key);
                }
            }
            let Ok(new_text) = apply_edits(text, &chosen) else { continue };
            if count > 0 && new_text != *text {
                *fixed.counts.entry(path.clone()).or_insert(0) += count;
                changed.push((path.clone(), new_text));
            }
        }
        if changed.is_empty() {
            break;
        }
        // The changed files are checked again from memory for the next round.
        findings.clear();
        for (path, new_text) in changed {
            let report = tree.check_text(&path, &new_text);
            if let Some(report) = report {
                let mut list = report.findings;
                list.extend(report.problems);
                findings.insert(path.clone(), list);
            }
            fixed.texts.entry(path.clone()).or_insert_with(|| (texts[&path].clone(), String::new()));
            texts.insert(path, new_text);
        }
    }
    tree.sync();
    for (path, (_, new)) in &mut fixed.texts {
        new.clone_from(&texts[path]);
    }
    fixed.texts.retain(|_, (old, new)| old != new);
    fixed.applied = named.iter().filter(|(key, _)| done.contains(*key)).map(|(_, id)| id.clone()).collect();
    for (key, id) in &named {
        if !done.contains(key) {
            fixed.skipped.push((id.clone(), "its fix overlaps another one; apply it on its own".into()));
        }
    }
    Ok(fixed)
}
