//! `tx0 hook` and `tx0 init --agents`: tx0 in the edit loop of coding agents.
//!
//! A hook runs after an agent edited files. It checks those files and reports the findings
//! the agent introduced in its session: those the files did not have before the agent's
//! first edit of them (see [`crate::session`]). Findings of high certainty go to standard
//! error with exit code 2, which hook runners such as Claude Code's feed back to the model;
//! less certain ones are hints that do not block. With nothing new it prints nothing and
//! exits with 0.
//!
//! `tx0 hook --before` runs before an edit and notes the files as they are, so the report
//! after the edit compares with exactly what was there. It never fails: what goes wrong
//! shows in the hook after the edit.
//!
//! Around a shell command the hook before it notes when the command started, and the hook
//! after it checks the files the command changed: those git lists as changed whose time is
//! not older than that start.
//!
//! What the agent should know without being blocked goes to it as context: hints, findings
//! the edit fixed, a file that does not parse, and a `tx0.toml` that keeps tx0 from
//! checking at all.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{BufRead, IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use tx0_fingerprint::Fingerprint;
use tx0_json::Value;
use tx0_rule::SUPPRESSION_RULE;

use crate::certainty::Certainty;
use crate::check::{Checked, Tree, shared_checker};
use crate::introduced::{self, Introduced};
use crate::session::{FileBase, Reported, Session, Source};
use crate::{Context, Error, State, Target, changes, last, timed};

/// How `tx0 hook` runs.
#[derive(Clone, Debug)]
pub(crate) struct HookOptions {
    /// Note the files before an edit instead of reporting after it.
    pub(crate) before: bool,
    /// The hook runs around shell commands: after one, it checks the files the command
    /// changed. Input that names a command and no file is taken the same way.
    pub(crate) shell: bool,
    /// The least certainty a finding needs to block.
    pub(crate) block: Certainty,
    /// Tokens the report may take.
    pub(crate) budget: usize,
    /// `--tier`, `--profile` and `--use`, with `profile` of `[hook]` in force.
    pub(crate) choice: crate::check::Choice,
}

impl Default for HookOptions {
    fn default() -> Self {
        Self {
            before: false,
            shell: false,
            block: Certainty::High,
            budget: introduced::BUDGET,
            choice: crate::check::Choice::default().for_hook(),
        }
    }
}

/// The input of a hook: the edited paths, the session and the event, if the client named
/// them.
#[derive(Clone, Debug, Default)]
struct Input {
    paths: Vec<PathBuf>,
    session: Option<String>,
    /// `hook_event_name` (Claude Code, Gemini CLI), which hints are answered for.
    event: Option<String>,
    /// `cwd`, the directory the agent works in.
    cwd: Option<PathBuf>,
    /// The tool's input has a `command`: a shell command ran, or is about to.
    command: bool,
    /// `tool_use_id`, which tells shell commands of one session apart.
    call: Option<String>,
}

/// The command the line for findings not shown names: it lists all of them.
const ALL_COMMAND: &str = "tx0 check --changed --hints --format agent --max-findings 0";

/// Files after a shell command that are checked at most; the others are counted.
const SHELL_FILES: usize = 20;

/// Writes the record of the last run, unless --no-cache says to store nothing.
fn save_record(context: &Context, state: &State, checked: &Checked, tree: &Tree<'_>) {
    if !context.no_cache {
        timed(context, "save last run", || {
            last::save(&state.last, checked, &tree.source(), None, &tree.runs());
        });
    }
}

/// Checks the files an agent edited, or notes them before an edit: those given, or those
/// named in the hook's JSON on standard input.
pub(crate) fn hook(
    files: &[&str],
    root: Option<&str>,
    options: &HookOptions,
    context: &Context,
    input: impl BufRead,
    out: &mut dyn std::io::Write,
) -> Result<(), Error> {
    let input = hook_input(files, input)?;
    let shell = input.paths.is_empty() && (options.shell || input.command);
    let result = match (options.before, shell) {
        (true, true) => command_starts(&input, root, context),
        (true, false) => before_edit(&input, root, options, context),
        (false, _) => after(&input, shell, root, options, context, out),
    };
    match result {
        // Before an edit there is nothing to tell the agent yet; the hook after it does.
        Err(_) if options.before => Ok(()),
        // A tx0.toml that cannot be used stops every check. The agent is told without being
        // blocked, so that it does not take the silence for files without problems.
        Err(Error::Config(path, problems)) => {
            let name = path
                .file_name()
                .map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
            let mut text = String::new();
            for problem in &problems {
                let _ = writeln!(text, "tx0 is not checking: {name}: {problem}");
            }
            let _ = writeln!(text, "fix {name}; `tx0 check` shows whether it can be read");
            give_context(input.event.as_deref(), &text, out)
        }
        other => other,
    }
}

/// Context for the model where the client takes it, without blocking: the hook's JSON
/// output when the input named its event, else text.
fn give_context(event: Option<&str>, text: &str, out: &mut dyn std::io::Write) -> Result<(), Error> {
    let io = Error::output;
    match event {
        Some(event) => {
            let mut w = tx0_json::Writer::new();
            w.begin_object().key("hookSpecificOutput").begin_object();
            w.field("hookEventName", event).field("additionalContext", text).end_object().end_object();
            writeln!(out, "{}", w.finish()).map_err(io)
        }
        None => out.write_all(text.as_bytes()).map_err(io),
    }
}

/// The root of the tree a shell command runs in: where the agent works, else the current
/// directory.
fn command_root(input: &Input, root: Option<&str>) -> Result<PathBuf, Error> {
    let cwd = input.cwd.as_deref().and_then(Path::to_str);
    Ok(Target::find(cwd.as_slice(), root)?.root)
}

/// Before a shell command: notes when it starts. Nothing else is looked at.
fn command_starts(input: &Input, root: Option<&str>, context: &Context) -> Result<(), Error> {
    let Some(id) = &input.session else { return Ok(()) };
    let root = command_root(input, root)?;
    let state = State::for_root(&root, context);
    Session::open(&state, id).start_command(input.call.as_deref().unwrap_or(""));
    Ok(())
}

/// Before an edit: notes the named files as they are.
fn before_edit(
    input: &Input,
    root: Option<&str>,
    options: &HookOptions,
    context: &Context,
) -> Result<(), Error> {
    let Some(id) = &input.session else { return Ok(()) };
    let Some((root, named)) = locate(input, root, context)? else { return Ok(()) };
    let state = timed(context, "state", || State::for_root(&root, context));
    let session = Session::open(&state, id);
    note_before(&root, shared_checker(), &session, &named, &options.choice, context)
}

/// A root and files below it, relative to it, with whether each exists.
type Located = (PathBuf, Vec<(String, bool)>);

/// The root of the named files and those of them a pack checks; `None` when there are none.
fn locate(input: &Input, root: Option<&str>, context: &Context) -> Result<Option<Located>, Error> {
    let cwd = std::env::current_dir().unwrap_or_default();
    let absolute = |path: &PathBuf| if path.is_absolute() { path.clone() } else { cwd.join(path) };
    // A symbolic link is not checked, as `tx0 check` does not follow them: its target may
    // lie outside the tree and would be reported under another name.
    let paths: Vec<PathBuf> = input
        .paths
        .iter()
        .filter(|p| !std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()))
        .cloned()
        .collect();
    // The first named file that exists; else the nearest directory that exists above the
    // first, which is several levels up for a file in directories the edit creates.
    let first = paths.iter().find(|p| p.exists()).map(absolute).or_else(|| {
        let first = absolute(paths.first()?);
        first.ancestors().skip(1).find(|dir| dir.is_dir()).map(Path::to_owned)
    });
    let Some(first) = first else { return Ok(None) };
    let Some(first_text) = first.to_str() else { return Ok(None) };
    let target = timed(context, "find root", || Target::find(&[first_text], root))?;
    let mut tree_root = target.root;
    // The tree the agent works in (its `cwd`). Without a repository or a tx0.toml above a
    // file, the file belongs to that tree when it lies inside, so that paths are relative to
    // where the agent works. A file outside it, and outside every other repository and tree
    // with a tx0.toml, such as a scratch file, is not the project's.
    if root.is_none()
        && let Some(cwd) = input.cwd.as_deref().and_then(Path::to_str)
    {
        let marked = |dir: &Path| dir.join(crate::check::CONFIG_FILE).is_file() || dir.join(".git").exists();
        if !marked(&tree_root) {
            let work = Target::find(&[cwd], None).ok().map(|t| t.root);
            match work {
                Some(work) if resolved(&first).starts_with(&work) => tree_root = work,
                _ => return Ok(None),
            }
        }
    }
    let rules = timed(context, "rules", shared_checker);
    let named = named_files(&paths, &tree_root, rules);
    Ok((!named.is_empty()).then_some((tree_root, named)))
}

/// The files a shell command changed: those changed since the last commit, or not known to
/// git, and those with findings reported in the session (which the command may have set
/// back to the commit), that a pack checks and that were written after the command
/// started, newest first; and how many more there were than are checked. Nothing outside a
/// git repository.
fn changed_by_command(
    root: &Path,
    started: SystemTime,
    rules: &tx0_check::Checker,
    session: &Session,
) -> (Vec<String>, usize) {
    let Ok(changed) = changes::Pending::start(root, "HEAD", true).and_then(changes::Pending::finish) else {
        return (Vec::new(), 0);
    };
    let mut candidates: BTreeSet<String> = changed.all().clone();
    candidates.extend(session.reported_paths());
    let mut written: Vec<(SystemTime, String)> = candidates
        .iter()
        .filter(|path| rules.handles(path))
        .filter_map(|path| {
            let time = std::fs::metadata(root.join(path))
                .ok()
                .filter(std::fs::Metadata::is_file)?
                .modified()
                .ok()?;
            (time >= started).then(|| (time, path.clone()))
        })
        .collect();
    written.sort_by(|a, b| b.cmp(a));
    let more = written.len().saturating_sub(SHELL_FILES);
    written.truncate(SHELL_FILES);
    (written.into_iter().map(|(_, path)| path).collect(), more)
}

/// A root, files below it with whether each exists, the session and the state of the root.
type Opened = (PathBuf, Vec<(String, bool)>, Option<Session>, State);

/// After a shell command: the root, the files the command changed, the session and the
/// state. A command the hook did not see start, or one outside a session, is left alone:
/// there is no telling which files it wrote.
fn from_command(
    input: &Input,
    root: Option<&str>,
    context: &Context,
    notes: &mut Vec<String>,
) -> Result<Option<Opened>, Error> {
    let Some(id) = &input.session else { return Ok(None) };
    let root = command_root(input, root)?;
    let state = State::for_root(&root, context);
    let session = Session::open(&state, id);
    let Some(started) = session.command_started(input.call.as_deref().unwrap_or("")) else {
        return Ok(None);
    };
    let rules = shared_checker();
    let (paths, more) =
        timed(context, "changed files", || changed_by_command(&root, started, rules, &session));
    if more > 0 {
        notes.push(format!(
            "{more} more files the command changed were not checked; `{ALL_COMMAND}` checks all changes"
        ));
    }
    let named: Vec<(String, bool)> = paths.into_iter().map(|p| (p, true)).collect();
    Ok(Some((root, named, Some(session), state)))
}

/// After an edit or a shell command: reports what it introduced, what it fixed, and what
/// kept tx0 from checking.
fn after(
    input: &Input,
    shell: bool,
    root: Option<&str>,
    options: &HookOptions,
    context: &Context,
    out: &mut dyn std::io::Write,
) -> Result<(), Error> {
    let rules = shared_checker();
    let mut notes: Vec<String> = Vec::new();
    let located = if shell {
        from_command(input, root, context, &mut notes)?
    } else {
        locate(input, root, context)?.map(|(root, named)| {
            let state = timed(context, "state", || State::for_root(&root, context));
            let session = input.session.as_deref().map(|id| Session::open(&state, id));
            (root, named, session, state)
        })
    };
    let Some((root, named, session, state)) = located else { return Ok(()) };
    if named.is_empty() && notes.is_empty() {
        return Ok(());
    }
    // A file whose content is what it was before the session cannot have anything new.
    let mut bases: BTreeMap<String, FileBase> = BTreeMap::new();
    let mut scope: Vec<String> = Vec::new();
    let mut unchanged: Vec<String> = Vec::new();
    let mut fixed: Vec<String> = Vec::new();
    for (path, exists) in &named {
        if !exists {
            // A removed file has nothing to check; what was reported in it went with it.
            if let Some(session) = &session {
                session.set_reported(path, &[]);
            }
            continue;
        }
        let base = session.as_ref().and_then(|s| s.get(path));
        if let Some(base) = &base
            && base.fingerprint.is_some()
            && base.fingerprint == fingerprint_of(&root.join(path))
        {
            unchanged.push(path.clone());
            continue;
        }
        if let Some(base) = base {
            bases.insert(path.clone(), base);
        }
        scope.push(path.clone());
    }
    // Back to what it was: everything reported in the file is gone.
    if let Some(session) = &session {
        for path in &unchanged {
            fixed.extend(session.reported(path).into_iter().map(|r| r.id));
            session.set_reported(path, &[]);
        }
    }
    if scope.is_empty() {
        return report(&Report::default(), &fixed, &notes, input, out);
    }
    let tree = timed(context, "open tree", || Tree::open(&root, rules, context, &options.choice))?;
    let checked = tree.check(&scope)?;
    // Locked by another program, not permitted or not parsed: the agent should know rather
    // than take the silence for a clean file.
    for skipped in &checked.report.skipped {
        notes.push(skipped.note());
    }
    let missing: Vec<String> = scope.iter().filter(|p| !bases.contains_key(*p)).cloned().collect();
    if !missing.is_empty() {
        let head = timed(context, "check at HEAD", || changes::bases_at(&tree, "HEAD", &missing));
        for (path, base) in head {
            let base = if base.source == Source::Absent { created_base(&tree, &path) } else { base };
            let base = match &session {
                Some(session) => session.put(&path, base),
                None => base,
            };
            bases.insert(path, base);
        }
    }
    let found = timed(context, "compare", || {
        Introduced::of(
            rules,
            &checked.all,
            |f| bases.get(&f.path).is_none_or(|base| !base.had(f)),
            options.block,
        )
    });
    notes.extend(syntax_notes(rules, &root, &checked, &scope, (&bases, session.as_ref())));
    let mut found = found;
    if let Some(session) = &session {
        let told = Told { session, tree: &tree, checked: &checked, scope: &scope, bases: &bases };
        told.apply(&mut found, &mut fixed, &mut notes);
    }
    if found.items.is_empty() {
        return report(&Report::default(), &fixed, &notes, input, out);
    }
    // The record lets `tx0 fix` and `tx0 explain` find the reported ids without checking the
    // tree; with nothing reported it is not worth the write, and --no-cache stores nothing.
    save_record(context, &state, &checked, &tree);
    let rendered = timed(context, "render", || {
        introduced::render(
            rules,
            &checked.all,
            &checked.ids,
            &found,
            &checked.sources(),
            options.budget,
            ALL_COMMAND,
        )
    });
    let text = if found.blocking() > 0 && context.console.progress() {
        terminal_report(&checked, &found, context)
    } else {
        rendered.text
    };
    report(&Report { text, blocking: found.blocking() > 0 }, &fixed, &notes, input, out)
}

/// What the session knows of a check: what was reported before, and what was said once.
struct Told<'a> {
    session: &'a Session,
    tree: &'a Tree<'a>,
    checked: &'a Checked,
    scope: &'a [String],
    bases: &'a BTreeMap<String, FileBase>,
}

impl Told<'_> {
    /// Records what is reported now and adds the findings that are gone to `fixed`; leaves
    /// out the hints shown before, since a hint is shown once per session and findings that
    /// block until they are fixed; and adds the notes given once per session.
    fn apply(&self, found: &mut Introduced, fixed: &mut Vec<String>, notes: &mut Vec<String>) {
        let (session, checked) = (self.session, self.checked);
        let previous: BTreeMap<&str, Vec<Reported>> =
            self.scope.iter().map(|path| (path.as_str(), session.reported(path))).collect();
        fixed.extend(track(session, &previous, checked, found));
        let told = |item: &introduced::Item| {
            let finding = &checked.all[item.index];
            !item.blocking
                && previous.get(finding.path.as_str()).is_some_and(|reported| {
                    reported.iter().any(|r| r.rule == finding.rule && r.identity == finding.identity)
                })
        };
        let before = found.items.len();
        found.items.retain(|item| !told(item));
        found.told = before - found.items.len();
        for path in &checked.report.unreadable {
            if self.scope.contains(path) && session.first_time(&format!("unreadable {path}")) {
                notes.push(format!("{path} is not valid UTF-8 and was not checked"));
            }
        }
        if found.existing > 0
            && let Some(note) = uncommitted_note(session, self.tree, checked, self.scope, self.bases)
        {
            notes.push(note);
        }
    }
}

/// The findings part of what the hook says.
#[derive(Debug, Default)]
struct Report {
    /// The rendered findings; empty with nothing new.
    text: String,
    /// Some of them block.
    blocking: bool,
}

/// Writes what the hook found: findings that block to standard error, with the exit code
/// that sends the agent back; else hints, fixes and notes as context.
fn report(
    found: &Report,
    fixed: &[String],
    notes: &[String],
    input: &Input,
    out: &mut dyn std::io::Write,
) -> Result<(), Error> {
    let mut tail = String::new();
    if !fixed.is_empty() {
        let _ = writeln!(tail, "fixed {}: {}", fixed.len(), fixed.join(" "));
    }
    for note in notes {
        let _ = writeln!(tail, "note: {note}");
    }
    if found.text.is_empty() && tail.is_empty() {
        return Ok(());
    }
    let mut text =
        if found.text.is_empty() { "tx0: no new problems\n".to_owned() } else { found.text.clone() };
    // Before the line of next steps, which ends a report.
    let at = text.trim_end_matches('\n').rfind('\n').map_or(0, |i| i + 1);
    if text[at..].starts_with("next: ") {
        text.insert_str(at, &tail);
    } else {
        text.push_str(&tail);
    }
    if found.blocking {
        return Err(Error::Feedback(text));
    }
    give_context(input.event.as_deref(), &text, out)
}

/// Updates what the session last reported in each checked file, and returns the ids of
/// the findings reported before that are gone now.
fn track(
    session: &Session,
    previous: &BTreeMap<&str, Vec<Reported>>,
    checked: &Checked,
    found: &Introduced,
) -> Vec<String> {
    let mut fixed = Vec::new();
    let present: BTreeSet<(&str, &str, Fingerprint)> =
        checked.all.iter().map(|f| (f.path.as_str(), f.rule.as_str(), f.identity)).collect();
    let mut now: BTreeMap<&str, Vec<Reported>> = BTreeMap::new();
    for item in &found.items {
        let finding = &checked.all[item.index];
        if finding.rule == SUPPRESSION_RULE {
            continue;
        }
        now.entry(&finding.path).or_default().push(Reported {
            rule: finding.rule.clone(),
            identity: finding.identity,
            id: checked.ids[item.index].clone(),
        });
    }
    for (path, before) in previous {
        let after = now.remove(path).unwrap_or_default();
        for gone in before.iter().filter(|r| !present.contains(&(*path, r.rule.as_str(), r.identity))) {
            fixed.push(gone.id.clone());
        }
        if *before != after {
            session.set_reported(path, &after);
        }
    }
    fixed
}

/// A note for each checked file with template syntax, once per session: the agent cannot
/// change that, but should not take the silence for a checked file.
fn templated_notes(checked: &Checked, scope: &[String], session: Option<&Session>) -> Vec<String> {
    checked
        .report
        .templated
        .iter()
        .filter(|path| scope.contains(path))
        .filter(|path| session.is_none_or(|s| s.first_time(&format!("templated {path}"))))
        .map(|path| crate::report::templated(path))
        .collect()
}

/// A note for each checked file that does not parse while its base did, with the line of
/// its first syntax error, and for each with template syntax (see [`templated_notes`]).
fn syntax_notes(
    rules: &tx0_check::Checker,
    root: &Path,
    checked: &Checked,
    scope: &[String],
    (bases, session): (&BTreeMap<String, FileBase>, Option<&Session>),
) -> Vec<String> {
    let skipped: BTreeSet<&str> = checked.report.skipped.iter().map(|s| s.path.as_str()).collect();
    let mut notes = Vec::new();
    for path in &checked.report.with_syntax_errors {
        if !scope.contains(path)
            || skipped.contains(path.as_str())
            || bases.get(path).is_some_and(|base| base.syntax_errors > 0)
        {
            continue;
        }
        let Some(pack) = rules.packs().iter().find(|p| p.handles(path)) else { continue };
        let Ok(bytes) = std::fs::read(root.join(path)) else { continue };
        let tree = (pack.parse)(&bytes);
        let Some(offset) = tree.errors().iter().map(|e| e.range.start).min() else { continue };
        // An error at the end of the file is on its last line that holds something.
        let filled = bytes.iter().rposition(|b| !b.is_ascii_whitespace()).unwrap_or(0);
        let end = usize::try_from(offset).unwrap_or(usize::MAX).min(filled);
        let line = bytes[..end].split(|b| *b == b'\n').count();
        notes.push(format!(
            "{path} does not parse: syntax error at line {line}; findings after it may be missing"
        ));
    }
    notes.extend(templated_notes(checked, scope, session));
    notes
}

/// Once per session: how many findings of the checked files come from changes that were
/// not committed when the session met the files, which the hook counts as there before.
/// Each file is compared with the last commit once per session.
fn uncommitted_note(
    session: &Session,
    tree: &Tree<'_>,
    checked: &Checked,
    scope: &[String],
    bases: &BTreeMap<String, FileBase>,
) -> Option<String> {
    let had = |f: &tx0_diagnostics::Finding| bases.get(&f.path).is_some_and(|base| base.had(f));
    let candidates: Vec<String> = scope
        .iter()
        .filter(|path| bases.get(*path).is_some_and(|base| base.source == Source::Before))
        .filter(|path| checked.all.iter().any(|f| f.path == **path && had(f)))
        .filter(|path| session.first_time(&format!("uncommitted {path}")))
        .cloned()
        .collect();
    if candidates.is_empty() || changes::head(&tree.root).is_err() {
        return None;
    }
    let committed = changes::bases_at(tree, "HEAD", &candidates);
    let count = checked
        .all
        .iter()
        .filter(|f| f.rule != SUPPRESSION_RULE && had(f))
        .filter(|f| committed.get(&f.path).is_some_and(|base| !base.had(f)))
        .count();
    (count > 0 && session.first_time("uncommitted")).then(|| {
        format!(
            "{count} {} in changes not committed before this session {} as there before and not \
             reported; `tx0 check --changed --hints --format agent` shows them",
            if count == 1 { "finding" } else { "findings" },
            if count == 1 { "counts" } else { "count" },
        )
    })
}

/// The findings that block, as `tx0 check` draws them, for a person who ran the hook in a
/// terminal.
fn terminal_report(checked: &crate::check::Checked, found: &Introduced, context: &Context) -> String {
    let console = &context.console;
    let look = tx0_diagnostics::Look { color: console.stderr_color(), width: console.width(), links: None };
    let mut text = String::new();
    let _ = tx0_diagnostics::paint(
        &mut text,
        &look,
        tx0_diagnostics::Paint::Bold,
        "tx0 found new problems in the edited files",
    );
    text.push_str("\n\n");
    let mut shown: Vec<usize> = found.items.iter().filter(|i| i.blocking).map(|i| i.index).collect();
    shown.sort_unstable();
    let refs: Vec<&tx0_diagnostics::Finding> = shown.iter().map(|&i| &checked.all[i]).collect();
    let ids: Vec<&str> = shown.iter().map(|&i| checked.ids[i].as_str()).collect();
    let _ = tx0_diagnostics::write_terminal(&mut text, &refs, &ids, &checked.sources(), &look);
    let summary = tx0_diagnostics::Summary::of(refs.iter().copied());
    let _ = crate::report::counts_line(&mut text, &look, &summary);
    text.push('\n');
    text
}

/// The input of a hook: the files given, or the hook's JSON on standard input.
/// The most a hook reads from standard input: agents send a few kilobytes of JSON, with an
/// edit's text at most, far below this.
pub(crate) const MAX_HOOK_INPUT: u64 = 64 << 20;

fn hook_input(files: &[&str], input: impl BufRead) -> Result<Input, Error> {
    if !files.is_empty() {
        return Ok(Input {
            paths: files.iter().map(PathBuf::from).collect(),
            session: crate::session::id_of(None),
            ..Input::default()
        });
    }
    let text = if let Some(text) = crate::daemon::take_input() {
        text
    } else {
        if std::io::stdin().is_terminal() {
            return Err(Error::Usage("hook needs files, or the hook's JSON on standard input".into()));
        }
        let mut text = String::new();
        let mut limited = input.take(MAX_HOOK_INPUT + 1);
        limited.read_to_string(&mut text).map_err(|e| Error::Io(PathBuf::from("<stdin>"), e))?;
        if text.len() as u64 > MAX_HOOK_INPUT {
            return Err(Error::Usage(format!(
                "the hook's JSON on standard input is larger than {} MiB",
                MAX_HOOK_INPUT >> 20
            )));
        }
        text
    };
    read_input(&text)
}

/// The paths relative to `root` of the files a pack checks, and whether each exists. Removed
/// files have nothing to check, but before an edit they are files the agent is about to
/// create.
fn named_files(paths: &[PathBuf], root: &Path, rules: &tx0_check::Checker) -> Vec<(String, bool)> {
    let mut named: Vec<(String, bool)> = Vec::new();
    for path in paths {
        let full = if path.is_absolute() {
            path.clone()
        } else {
            std::env::current_dir().unwrap_or_default().join(path)
        };
        // A file that does not exist yet is found through the nearest directory above it
        // that does, which for a file in new directories is several levels up. The root is
        // in the ordinary form (`C:\work`, not `\\?\C:\work` on Windows), and so must the
        // path be for it to be found below the root.
        let full = resolved(&full);
        let Ok(relative) = full.strip_prefix(root) else { continue };
        let Some(relative) = relative.to_str().map(|r| r.replace('\\', "/")) else { continue };
        if relative.is_empty() || !rules.handles(&relative) {
            continue;
        }
        let exists = full.is_file();
        if !named.iter().any(|(p, _)| *p == relative) {
            named.push((relative, exists));
        }
    }
    named.sort();
    named
}

/// `path` in canonical form, as far as it exists: the part that does not is appended to the
/// canonical form of the part that does.
fn resolved(path: &Path) -> PathBuf {
    let mut rest: Vec<&std::ffi::OsStr> = Vec::new();
    let mut dir = path;
    loop {
        if let Ok(found) = tx0_sys::path::canonicalize(dir) {
            return rest.iter().rev().fold(found, |path, name| path.join(name));
        }
        match (dir.parent(), dir.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name);
                dir = parent;
            }
            _ => return path.to_owned(),
        }
    }
}

/// Notes the files before an edit, those the session has no base of yet.
fn note_before(
    root: &Path,
    rules: &tx0_check::Checker,
    session: &Session,
    named: &[(String, bool)],
    choice: &crate::check::Choice,
    context: &Context,
) -> Result<(), Error> {
    let fresh: Vec<&(String, bool)> = named.iter().filter(|(path, _)| session.get(path).is_none()).collect();
    if fresh.is_empty() {
        return Ok(());
    }
    let tree = Tree::open(root, rules, context, choice)?;
    // The files as they are before the edit, checked together as the check after it will
    // check them, so that findings of the second phase compare too.
    let mut read: Vec<(&str, tx0_fingerprint::Fingerprint, String)> = Vec::new();
    for (path, exists) in fresh {
        if !*exists {
            session.put(path, created_base(&tree, path));
            continue;
        }
        let Ok(bytes) = std::fs::read(root.join(path)) else { continue };
        let fingerprint = tx0_check::content_fingerprint(&bytes);
        read.push((path.as_str(), fingerprint, String::from_utf8_lossy(&bytes).into_owned()));
    }
    let texts: Vec<(&str, &str)> = read.iter().map(|(p, _, t)| (*p, t.as_str())).collect();
    let reports = timed(context, "check before", || tree.check_texts(&texts));
    for ((path, fingerprint, _), report) in read.iter().zip(reports) {
        session.put(path, FileBase::of(*fingerprint, Source::Before, report.as_ref()));
    }
    tree.sync();
    Ok(())
}

/// The base of a file the agent creates: empty, but with the findings that tracked files
/// of the same name had at the last commit, so that moving a file by writing it anew and
/// removing the old one does not report the old findings as new.
fn created_base(tree: &Tree<'_>, path: &str) -> FileBase {
    let mut base = FileBase::absent();
    let others = changes::same_name(&tree.root, path);
    if !others.is_empty() {
        for other in changes::bases_at(tree, "HEAD", &others).values() {
            base.take_findings(other);
        }
    }
    base
}

fn fingerprint_of(path: &Path) -> Option<tx0_fingerprint::Fingerprint> {
    std::fs::read(path).ok().map(|bytes| tx0_check::content_fingerprint(&bytes))
}

/// The paths, session and event of a hook's JSON: `tool_input.file_path` and the like,
/// relative to `cwd`.
fn read_input(text: &str) -> Result<Input, Error> {
    if text.trim().is_empty() {
        return Ok(Input::default());
    }
    let value =
        tx0_json::parse(text).map_err(|e| Error::Invalid(format!("the hook's input is not JSON: {e}")))?;
    let cwd = value.get("cwd").and_then(Value::as_str).map(PathBuf::from);
    let mut found = Vec::new();
    let keys = ["file_path", "path", "notebook_path", "filePath", "absolute_path"];
    let mut places: Vec<&Value> = vec![&value];
    let mut command = false;
    for container in ["tool_input", "toolInput", "tool_args"] {
        if let Some(input) = value.get(container) {
            places.insert(0, input);
            command |= input.get("command").and_then(Value::as_str).is_some();
            if let Some(edits) = input.get("edits").and_then(Value::as_array) {
                places.extend(edits);
            }
        }
    }
    for place in places {
        for key in keys {
            if let Some(path) = place.get(key).and_then(Value::as_str) {
                let path = Path::new(path);
                let full = match &cwd {
                    Some(cwd) if path.is_relative() => cwd.join(path),
                    _ => path.to_owned(),
                };
                if !found.contains(&full) {
                    found.push(full);
                }
            }
        }
    }
    let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    Ok(Input {
        paths: found,
        session: crate::session::id_of(Some(&value)),
        event: text("hook_event_name"),
        cwd,
        command,
        call: text("tool_use_id"),
    })
}

#[cfg(test)]
mod tests {
    use super::named_files;

    /// Hooks name files in whatever form the client has: relative, absolute, through the
    /// verbatim prefix on Windows, or not created yet, also in directories not created yet. Each is found below the root, which is
    /// in the ordinary form.
    #[test]
    fn named_files_are_found_below_the_root_in_every_form() {
        let dir = tx0_testkit::TempDir::new();
        let root = tx0_sys::path::canonicalize(dir.path()).unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/a.go"), "package a\n").unwrap();
        let outside = tx0_testkit::TempDir::new();
        std::fs::write(outside.path().join("b.go"), "package b\n").unwrap();
        let mut paths = vec![
            root.join("src/a.go"),
            root.join("src").join("..").join("src").join("a.go"),
            root.join("src/new.go"),
            root.join("src/deep/er/new.go"),
            outside.path().join("b.go"),
        ];
        // What `std::fs::canonicalize` returns on Windows, and some clients send.
        let verbatim = std::fs::canonicalize(root.join("src/a.go")).unwrap();
        if cfg!(windows) {
            assert!(verbatim.to_string_lossy().starts_with(r"\\?\"), "{}", verbatim.display());
        }
        paths.push(verbatim);
        paths.push(std::fs::canonicalize(root.join("src")).unwrap().join("other.go"));
        let named = named_files(&paths, &root, crate::check::shared_checker());
        assert_eq!(
            named,
            [
                ("src/a.go".to_owned(), true),
                ("src/deep/er/new.go".to_owned(), false),
                ("src/new.go".to_owned(), false),
                ("src/other.go".to_owned(), false)
            ]
        );
    }
}
