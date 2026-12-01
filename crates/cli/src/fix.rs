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

use tx0_diagnostics::{
    Applicability, Edit, Finding, Paint, apply_edits, edit_hunks, link, paint, unified_diff,
};
use tx0_fingerprint::Fingerprint;
use tx0_rule::LanguagePack;

use crate::check::{Checked, Tree, checker};
use crate::console::{Console, count, plural};
use crate::{Context, Error, Target, atomic};

const ROUNDS: usize = 4;

/// Lines of context in printed diffs, as `diff -u` uses.
const CONTEXT: usize = 3;

#[derive(Clone, Debug, Default)]
#[allow(clippy::struct_excessive_bools, reason = "independent switches of the command and the tool")]
pub(crate) struct Options<'a> {
    pub(crate) unsafe_too: bool,
    pub(crate) dry_run: bool,
    pub(crate) diff: bool,
    /// Ids of the findings whose fixes to apply; all allowed fixes when empty.
    pub(crate) ids: Vec<&'a str>,
    /// Apply the fixes of named findings only when they are safe; the others are skipped
    /// with their diff.
    pub(crate) named_safe_only: bool,
    /// How the caller allows unsafe fixes, for the reason a skipped one gives: `--unsafe`
    /// on the command line, `unsafe: true` in the tool.
    pub(crate) unsafe_flag: &'a str,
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
    /// The ids of the named findings whose fix is unsafe and was not allowed.
    pub(crate) needs_unsafe: Vec<String>,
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
    choice: &crate::check::Choice,
    context: &Context,
    out: &mut dyn Write,
) -> Result<(), Error> {
    let console = &context.console;
    let checker = checker();
    let tree = Tree::open(&target.root, &checker, context, choice)?.with_recorded_rules(&options.ids);
    let fixed = compute(&tree, target, options)?;
    if !options.dry_run {
        write(&tree, &fixed)?;
    }
    let output = Error::output;
    if console.rich() {
        rich(&tree, &fixed, options, console, out).map_err(output)?;
        if options.ids.len() == fixed.skipped.len() && !options.ids.is_empty() {
            return Err(Error::Invalid("no fix was applied".into()));
        }
        return Ok(());
    }
    let mut report = String::new();
    for (path, count) in &fixed.counts {
        let verb = if options.dry_run { "would fix" } else { "fixed" };
        let _ = writeln!(report, "{verb} {count} in {path}");
    }
    for (id, reason) in &fixed.skipped {
        let _ = writeln!(report, "not fixed: {id}: {reason}");
    }
    let verb = if options.dry_run { "would be applied" } else { "applied" };
    let (n, files) = (fixed.total(), fixed.counts.len());
    let _ = writeln!(
        report,
        "{n} {} {verb} in {files} {}",
        crate::console::noun(n, "fix", "fixes"),
        crate::console::noun(files, "file", "files")
    );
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

/// The report of a run for a terminal: each file with its count, what was not fixed and
/// why, the totals, and the diff in color when asked for.
fn rich(
    tree: &Tree<'_>,
    fixed: &Fixed,
    options: &Options<'_>,
    console: &Console,
    out: &mut dyn Write,
) -> std::io::Result<()> {
    let links = console.links(&tree.root);
    let look = console.look(links.as_deref());
    let mut report = String::new();
    if options.diff {
        for line in fixed.diff().lines() {
            let paint_of = match line.as_bytes().first() {
                _ if line.starts_with("+++") || line.starts_with("---") => Some(Paint::Bold),
                Some(b'+') => Some(Paint::Green),
                Some(b'-') => Some(Paint::Red),
                Some(b'@') => Some(Paint::Cyan),
                _ => None,
            };
            let _ = match paint_of {
                Some(p) => paint(&mut report, &look, p, line),
                None => report.write_str(line),
            };
            report.push('\n');
        }
        if !fixed.texts.is_empty() {
            report.push('\n');
        }
    }
    let verb = if options.dry_run { "would fix" } else { "fixed" };
    for (path, count) in &fixed.counts {
        let _ = paint(&mut report, &look, Paint::Green, "✔");
        let _ = write!(report, " {verb} {} in ", plural(*count, "finding", "findings"));
        let _ = link(&mut report, &look, path, |out| paint(out, &look, Paint::Bold, path));
        report.push('\n');
    }
    for (id, reason) in &fixed.skipped {
        let _ = paint(&mut report, &look, Paint::Yellow, "⊘");
        let _ = write!(report, " not fixed: ");
        let _ = paint(&mut report, &look, Paint::Bold, id);
        let _ = writeln!(report, ": {reason}");
    }
    let applied = if options.dry_run { "would be applied" } else { "applied" };
    let total = format!(
        "{} {applied} in {}",
        plural(fixed.total(), "fix", "fixes"),
        plural(fixed.counts.len(), "file", "files")
    );
    let _ = paint(&mut report, &look, if fixed.total() > 0 { Paint::BoldGreen } else { Paint::Bold }, &total);
    if !fixed.skipped.is_empty() {
        let _ = paint(&mut report, &look, Paint::Dim, &format!(", {} skipped", count(fixed.skipped.len())));
    }
    report.push('\n');
    if options.dry_run && !options.diff && fixed.total() > 0 {
        let _ = crate::report::hint(&mut report, &look, "`tx0 fix --dry-run --diff` shows the changes");
    }
    out.write_all(report.as_bytes())
}

/// Writes the changed files, if each still holds the text its fixes were computed from.
/// Nothing is written when one of them has changed since.
pub(crate) fn write(tree: &Tree<'_>, fixed: &Fixed) -> Result<(), Error> {
    for (path, (old, _)) in &fixed.texts {
        let file = tree.root.join(path);
        let now = fs::read(&file).map_err(|e| Error::Io(file.clone(), e))?;
        if now != old.as_bytes() {
            return Err(Error::Invalid(format!(
                "{path} changed after it was checked; nothing was written, fix it again"
            )));
        }
    }
    for (path, (_, new)) in &fixed.texts {
        let file = tree.root.join(path);
        atomic::replace(&file, new.as_bytes(), true).map_err(|e| Error::Io(file.clone(), e))?;
    }
    Ok(())
}

fn changed_reason() -> String {
    "the file changed after it was checked; run the fix again".into()
}

/// The named findings whose fixes may be applied, by path and identity, which survive the
/// edits of other fixes. The others are recorded as skipped, with the reason.
///
/// An id that names no finding is skipped as well, so that one stale id does not stop the
/// others; when no id names a finding, the first of them is the error.
fn named_fixes(
    checked: &Checked,
    options: &Options<'_>,
    fixed: &mut Fixed,
) -> Result<BTreeMap<(String, Fingerprint), String>, Error> {
    let found: Vec<Result<usize, Error>> = options.ids.iter().map(|id| checked.find(id)).collect();
    if !found.is_empty() && found.iter().all(Result::is_err) {
        return Err(found.into_iter().find_map(Result::err).expect("all are errors"));
    }
    let mut named = BTreeMap::new();
    for (id, at) in options.ids.iter().zip(found) {
        let at = match at {
            Ok(at) => at,
            Err(e) => {
                fixed.skipped.push(((*id).to_owned(), e.to_string().trim_end().to_owned()));
                continue;
            }
        };
        let finding = &checked.all[at];
        let id = checked.ids[at].clone();
        match &finding.fix {
            _ if checked.changed.contains(&finding.path) => fixed.skipped.push((id, changed_reason())),
            None => fixed.skipped.push((id, "it has no fix; change the code by hand so that its message no longer holds, or suppress it with a reason if it is wrong".into())),
            Some(fix) if fix.applicability == Applicability::Suggestion => {
                let diff = named_diff(checked, finding, &fix.edits);
                fixed.skipped.push((id, format!("its fix is a suggestion to complete by hand:\n{diff}")));
            }
            Some(fix) if options.named_safe_only && fix.applicability == Applicability::Unsafe => {
                let diff = named_diff(checked, finding, &fix.edits);
                fixed.needs_unsafe.push(id.clone());
                fixed.skipped.push((
                    id,
                    format!(
                        "its fix may change behaviour; apply it with {} if it is right:\n{diff}",
                        options.unsafe_flag
                    ),
                ));
            }
            Some(_) => {
                named.insert((finding.path.clone(), finding.identity), id);
            }
        }
    }
    Ok(named)
}

/// The diff of a fix that is not applied, with the file it is in, as every diff names it.
fn named_diff(checked: &Checked, finding: &Finding, edits: &[Edit]) -> String {
    let hunks = edit_hunks(&checked.text(&finding.path), edits, 0).unwrap_or_default();
    format!("--- a/{path}\n+++ b/{path}\n{hunks}", path = finding.path)
}

/// The fixes of a run, applied in memory.
pub(crate) fn compute(tree: &Tree<'_>, target: &Target, options: &Options<'_>) -> Result<Fixed, Error> {
    // Without ids, the files within the scope.
    let checked = tree.check_ids(&options.ids, &target.scope)?;
    let mut fixed = Fixed::default();
    let named = named_fixes(&checked, options, &mut fixed)?;
    if !options.ids.is_empty() && named.is_empty() {
        return Ok(fixed);
    }
    let (mut findings, mut texts) = by_file(&checked);
    let mut done: BTreeSet<(String, Fingerprint)> = BTreeSet::new();
    // Fixes that would add syntax errors, with their rules: a bug in the rule.
    let mut broken: BTreeMap<(String, Fingerprint), String> = BTreeMap::new();
    for _ in 0..ROUNDS {
        let mut changed = Vec::new();
        for (path, list) in &findings {
            let Some(text) = texts.get(path) else { continue };
            let mut guard = SyntaxGuard::new(tree.checker.packs(), path, text);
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
                if !allowed || broken.contains_key(&key) {
                    continue;
                }
                let mut candidate = chosen.clone();
                candidate.extend(fix.edits.iter().cloned());
                match guard.apply(&candidate) {
                    Guarded::Invalid => continue,
                    Guarded::Breaks => {
                        broken.insert(key, finding.rule.clone());
                        continue;
                    }
                    Guarded::Parses(_) => {}
                }
                chosen = candidate;
                count += 1;
                done.insert(key);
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
            let report = tree.check_text_whole(&path, &new_text);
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
        if broken.contains_key(key) {
            fixed.skipped.push((id.clone(), BREAKS_SYNTAX.into()));
        } else if !done.contains(key) {
            fixed.skipped.push((id.clone(), "its fix overlaps another one; apply it on its own".into()));
        }
    }
    if options.ids.is_empty() {
        skip_unnamed(&mut fixed, &checked, &broken);
    }
    Ok(fixed)
}

/// The findings of a check by file, and the texts of the files that have fixes; the others
/// are never read.
fn by_file(checked: &Checked) -> (BTreeMap<String, Vec<Finding>>, BTreeMap<String, String>) {
    let mut findings: BTreeMap<String, Vec<Finding>> = BTreeMap::new();
    for finding in &checked.all {
        findings.entry(finding.path.clone()).or_default().push(finding.clone());
    }
    let texts = findings
        .iter()
        .filter(|(_, list)| list.iter().any(|f| f.fix.is_some()))
        .filter_map(|(path, _)| Some((path.clone(), checked.unchanged_text(path)?)))
        .collect();
    (findings, texts)
}

/// Says which files and fixes a run without ids left out.
fn skip_unnamed(fixed: &mut Fixed, checked: &Checked, broken: &BTreeMap<(String, Fingerprint), String>) {
    for path in &checked.changed {
        if checked.all.iter().any(|f| &f.path == path && f.fix.is_some()) {
            fixed.skipped.push((path.clone(), changed_reason()));
        }
    }
    for ((path, _), rule) in broken {
        fixed.skipped.push((format!("{path} ({rule})"), BREAKS_SYNTAX.into()));
    }
}

const BREAKS_SYNTAX: &str =
    "its fix would break the syntax of the file; this is a bug in the rule, please report it";

/// Tells whether edits add syntax errors to the text of a file, in the language of the
/// file. Every way tx0 applies or offers a fix asks it first (`tx0 fix`, the `fix` tool, the
/// hook, code actions), so a fix that does not parse is never written, whatever its rule
/// says about it.
pub(crate) struct SyntaxGuard<'p, 't> {
    pack: Option<&'p LanguagePack>,
    text: &'t str,
    /// The syntax errors of `text`, once asked for.
    errors: Option<usize>,
}

/// What applying edits through a [`SyntaxGuard`] gives.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Guarded {
    /// The new text, with no more syntax errors than the old one.
    Parses(String),
    /// The new text has more syntax errors than the old one.
    Breaks,
    /// The edits overlap or fall outside the text.
    Invalid,
}

impl<'p, 't> SyntaxGuard<'p, 't> {
    pub(crate) fn new(packs: &'p [LanguagePack], path: &str, text: &'t str) -> Self {
        Self { pack: packs.iter().find(|p| p.handles(path)), text, errors: None }
    }

    pub(crate) fn apply(&mut self, edits: &[Edit]) -> Guarded {
        let Ok(new) = apply_edits(self.text, edits) else { return Guarded::Invalid };
        let Some(pack) = self.pack else { return Guarded::Parses(new) };
        let errors = |text: &str| (pack.parse)(text.as_bytes()).errors().len();
        let before = *self.errors.get_or_insert_with(|| errors(self.text));
        if errors(&new) > before { Guarded::Breaks } else { Guarded::Parses(new) }
    }

    /// Whether `edits` cannot be applied or add syntax errors.
    pub(crate) fn rejects(&mut self, edits: &[Edit]) -> bool {
        !matches!(self.apply(edits), Guarded::Parses(_))
    }
}

/// The findings at `shown` whose fix cannot be applied to the text of its file or adds
/// syntax errors to it, for outputs that show fixes for an agent or a person to apply by
/// hand. They are shown [`without_fix`].
pub(crate) fn broken_fixes(
    packs: &[LanguagePack],
    findings: &[Finding],
    shown: impl IntoIterator<Item = usize>,
    text_of: impl Fn(&str) -> Option<String>,
) -> BTreeSet<usize> {
    let mut by_path: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for at in shown {
        if let Some(finding) = findings.get(at)
            && finding.fix.as_ref().is_some_and(|f| f.applicability != Applicability::Suggestion)
        {
            by_path.entry(finding.path.as_str()).or_default().push(at);
        }
    }
    let mut broken = BTreeSet::new();
    for (path, list) in by_path {
        let Some(text) = text_of(path) else { continue };
        let mut guard = SyntaxGuard::new(packs, path, &text);
        broken.extend(
            list.into_iter().filter(|&at| findings[at].fix.as_ref().is_some_and(|f| guard.rejects(&f.edits))),
        );
    }
    broken
}

/// A finding whose fix does not parse, as it is shown: without the fix, with a note that
/// says why.
pub(crate) fn without_fix(finding: &Finding) -> Finding {
    let mut shown = finding.clone();
    shown.fix = None;
    shown.notes.push(BROKEN_FIX_NOTE.into());
    shown
}

/// The note on a finding whose fix was taken off because it does not parse.
pub(crate) const BROKEN_FIX_NOTE: &str =
    "the fix of this rule would break the syntax of the file here, so it is not offered";

#[cfg(test)]
mod tests {
    use super::*;

    const BEFORE: &str = "x = f\"hello\"\n";

    fn context(dir: &std::path::Path) -> Context {
        Context {
            cache: dir.join("cache"),
            no_cache: false,
            cache_budget: None,
            timings: false,
            today: tx0_diagnostics::suppress::Date { year: 2026, month: 1, day: 1 },
            console: crate::console::Console::default(),
        }
    }

    #[test]
    fn fixes_are_not_written_over_a_file_that_changed_since_the_check() {
        let dir = tx0_testkit::TempDir::new();
        let root = dir.path().join("tree");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("z.py"), BEFORE).unwrap();
        fs::write(root.join("tx0.toml"), "tier = \"all\"\n").unwrap();
        let context = context(dir.path());
        let checker = checker();
        let tree = Tree::open(&root, &checker, &context, &crate::check::Choice::default()).unwrap();
        let target = Target { root: root.clone(), scope: Vec::new() };
        // The fix is of a rule outside tier default, so unsafe.
        let options = Options { unsafe_too: true, ..Options::default() };
        let fixed = compute(&tree, &target, &options).unwrap();
        assert_eq!(fixed.total(), 1, "{:?}", fixed.skipped);
        // An editor saves another text before the fix is written.
        let other = "value = 1\nprint(value)\n";
        fs::write(root.join("z.py"), other).unwrap();
        assert!(matches!(write(&tree, &fixed), Err(Error::Invalid(_))));
        assert_eq!(fs::read_to_string(root.join("z.py")).unwrap(), other);
        // Unchanged, the fix is written, and nothing else is left in the directory.
        fs::write(root.join("z.py"), BEFORE).unwrap();
        let fixed = compute(&tree, &target, &options).unwrap();
        write(&tree, &fixed).unwrap();
        assert_eq!(fs::read_to_string(root.join("z.py")).unwrap(), "x = \"hello\"\n");
        let names: Vec<_> = fs::read_dir(&root).unwrap().map(|e| e.unwrap().file_name()).collect();
        let mut names: Vec<_> = names.iter().filter_map(|n| n.to_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["tx0.toml", "z.py"]);
    }

    #[test]
    fn fixes_that_would_break_the_syntax_are_not_applied() {
        let dir = tx0_testkit::TempDir::new();
        let root = dir.path().join("tree");
        fs::create_dir_all(&root).unwrap();
        // `start != time.Time{}` in a condition does not parse: the brace opens the block.
        let go = "package p\n\nimport \"time\"\n\nfunc f(start time.Time) bool {\n\tif !(start == time.Time{}) {\n\t\treturn true\n\t}\n\treturn false\n}\n";
        fs::write(root.join("p.go"), go).unwrap();
        fs::write(root.join("tx0.toml"), "tier = \"all\"\n").unwrap();
        let context = context(dir.path());
        let checker = checker();
        let tree = Tree::open(&root, &checker, &context, &crate::check::Choice::default()).unwrap();
        let target = Target { root: root.clone(), scope: Vec::new() };
        let options = Options { unsafe_too: true, ..Options::default() };
        let fixed = compute(&tree, &target, &options).unwrap();
        assert_eq!(fixed.total(), 0, "{:?}", fixed.texts);
        assert_eq!(fixed.skipped, [("p.go (tx0/go:negated-equality)".to_owned(), BREAKS_SYNTAX.to_owned())]);
    }

    fn finding(path: &str, edits: &[(u32, u32, &str)]) -> Finding {
        Finding {
            rule: "tx0/go:x".into(),
            severity: tx0_diagnostics::Severity::Warning,
            path: path.into(),
            span: tx0_diagnostics::Span::new(0, 0),
            message: String::new(),
            labels: Vec::new(),
            notes: Vec::new(),
            fix: Some(tx0_diagnostics::Fix {
                description: String::new(),
                applicability: Applicability::Unsafe,
                edits: edits
                    .iter()
                    .map(|(s, e, r)| Edit {
                        span: tx0_diagnostics::Span::new(*s, *e),
                        replacement: (*r).into(),
                    })
                    .collect(),
            }),
            identity: tx0_diagnostics::identity("tx0/go:x", "", "", 0),
        }
    }

    // `func f(a string, b ...string)`: the parameter list of a variadic function.
    const VARIADIC: &str = "package p\n\nfunc f(a string, b ...string) {}\n";

    #[test]
    fn the_guard_rejects_edits_that_add_syntax_errors() {
        let checker = checker();
        let mut guard = SyntaxGuard::new(checker.packs(), "p.go", VARIADIC);
        // Removing the closing parenthesis of the parameters does not parse.
        let close = u32::try_from(VARIADIC.find(") {").unwrap()).unwrap();
        assert_eq!(
            guard.apply(&[Edit {
                span: tx0_diagnostics::Span::new(close, close + 1),
                replacement: String::new()
            }]),
            Guarded::Breaks
        );
        // Renaming a parameter does.
        let a = u32::try_from(VARIADIC.find("a string").unwrap()).unwrap();
        let renamed =
            guard.apply(&[Edit { span: tx0_diagnostics::Span::new(a, a + 1), replacement: "x".into() }]);
        assert_eq!(renamed, Guarded::Parses(VARIADIC.replace("a string", "x string")));
        assert_eq!(
            guard.apply(&[Edit { span: tx0_diagnostics::Span::new(0, 999), replacement: String::new() }]),
            Guarded::Invalid
        );
        // A file no pack handles is not parsed.
        let mut other = SyntaxGuard::new(checker.packs(), "notes.unknown", "(");
        assert!(!other.rejects(&[Edit { span: tx0_diagnostics::Span::new(0, 1), replacement: "((".into() }]));
    }

    #[test]
    fn shown_fixes_that_break_the_syntax_are_found_and_shown_with_a_note() {
        let checker = checker();
        let close = u32::try_from(VARIADIC.find(") {").unwrap()).unwrap();
        let a = u32::try_from(VARIADIC.find("a string").unwrap()).unwrap();
        let findings = vec![
            finding("p.go", &[(close, close + 1, "")]),
            finding("p.go", &[(a, a + 1, "x")]),
            finding("p.go", &[(close, close + 1, "")]),
        ];
        // The third is not shown, so it is not looked at.
        let broken = broken_fixes(checker.packs(), &findings, [0, 1], |_| Some(VARIADIC.to_owned()));
        assert_eq!(broken.into_iter().collect::<Vec<_>>(), [0]);
        let shown = without_fix(&findings[0]);
        assert!(shown.fix.is_none());
        assert_eq!(shown.notes, [BROKEN_FIX_NOTE]);
    }
}
