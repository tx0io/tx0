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
//! after the edit compares with exactly what was there.

use std::collections::BTreeMap;
use std::io::{BufRead, IsTerminal, Read};
use std::path::{Path, PathBuf};

use tx0_json::Value;

use crate::certainty::Certainty;
use crate::check::{Checked, Tree, shared_checker};
use crate::introduced::{self, Introduced};
use crate::session::{FileBase, Session, Source};
use crate::{Context, Error, State, Target, changes, last, timed};

/// How `tx0 hook` runs.
#[derive(Clone, Debug)]
pub(crate) struct HookOptions {
    /// Note the files before an edit instead of reporting after it.
    pub(crate) before: bool,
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
}

/// Writes the record of the last run, unless --no-cache says to store nothing.
fn save_record(context: &Context, state: &State, checked: &Checked, tree: &Tree<'_>) {
    if !context.no_cache {
        timed(context, "save last run", || last::save(&state.last, checked, &tree.config_digest, None));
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
    if input.paths.is_empty() {
        return Ok(());
    }
    let start: Vec<&Path> = input.paths.iter().filter(|p| p.exists()).map(PathBuf::as_path).collect();
    let first = start.first().copied().or_else(|| input.paths.first().and_then(|p| p.parent()));
    let Some(first) = first.and_then(Path::to_str) else { return Ok(()) };
    let base_target = timed(context, "find root", || Target::find(&[first], root))?;
    let rules = timed(context, "rules", shared_checker);
    let named = named_files(&input.paths, &base_target.root, rules);
    if named.is_empty() {
        return Ok(());
    }
    let state = timed(context, "state", || State::for_root(&base_target.root, context));
    let session = input.session.as_deref().map(|id| Session::open(&state, id));
    if options.before {
        let Some(session) = session else { return Ok(()) };
        return note_before(&base_target.root, rules, &session, &named, &options.choice, context);
    }
    // A file whose content is what it was before the session cannot have anything new.
    let mut bases: BTreeMap<String, FileBase> = BTreeMap::new();
    let mut scope: Vec<String> = Vec::new();
    for (path, exists) in &named {
        if !exists {
            continue;
        }
        let base = session.as_ref().and_then(|s| s.get(path));
        if let Some(base) = &base
            && base.fingerprint.is_some()
            && base.fingerprint == fingerprint_of(&base_target.root.join(path))
        {
            continue;
        }
        if let Some(base) = base {
            bases.insert(path.clone(), base);
        }
        scope.push(path.clone());
    }
    if scope.is_empty() {
        return Ok(());
    }
    let tree =
        timed(context, "open tree", || Tree::open(&base_target.root, rules, context, &options.choice))?;
    let checked = tree.check(&scope)?;
    // Locked by another program or not permitted: nothing could be checked, and the agent
    // should know rather than take the silence for a clean file.
    for skipped in &checked.report.skipped {
        eprintln!("tx0: {}", skipped.note());
    }
    let missing: Vec<String> = scope.iter().filter(|p| !bases.contains_key(*p)).cloned().collect();
    if !missing.is_empty() {
        let head = timed(context, "check at HEAD", || changes::bases_at(&tree, "HEAD", &missing));
        for (path, base) in head {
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
    if found.items.is_empty() {
        return Ok(());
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
            "tx0 check --changed --format agent",
        )
    });
    if found.blocking() > 0 && context.console.progress() {
        return Err(Error::Feedback(terminal_report(&checked, &found, context)));
    }
    if found.blocking() > 0 {
        return Err(Error::Feedback(rendered.text));
    }
    // Hints only: context for the model where the client takes it, without blocking.
    let io = Error::output;
    match input.event.as_deref() {
        Some(event) => {
            let mut w = tx0_json::Writer::new();
            w.begin_object().key("hookSpecificOutput").begin_object();
            w.field("hookEventName", event)
                .field("additionalContext", &rendered.text)
                .end_object()
                .end_object();
            writeln!(out, "{}", w.finish()).map_err(io)
        }
        None => out.write_all(rendered.text.as_bytes()).map_err(io),
    }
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
            event: None,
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
        // A file that does not exist yet is found through its directory. The root is in the
        // ordinary form (`C:\work`, not `\\?\C:\work` on Windows), and so must the path be for
        // it to be found below the root.
        let full = tx0_sys::path::canonicalize(&full).unwrap_or_else(|_| {
            match (full.parent().and_then(|d| tx0_sys::path::canonicalize(d).ok()), full.file_name()) {
                (Some(dir), Some(name)) => dir.join(name),
                _ => full.clone(),
            }
        });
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
            session.put(path, FileBase::absent());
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
    for container in ["tool_input", "toolInput", "tool_args"] {
        if let Some(input) = value.get(container) {
            places.insert(0, input);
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
    let event = value.get("hook_event_name").and_then(Value::as_str).map(str::to_owned);
    Ok(Input { paths: found, session: crate::session::id_of(Some(&value)), event })
}

#[cfg(test)]
mod tests {
    use super::named_files;

    /// Hooks name files in whatever form the client has: relative, absolute, through the
    /// verbatim prefix on Windows, or not created yet. Each is found below the root, which is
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
                ("src/new.go".to_owned(), false),
                ("src/other.go".to_owned(), false)
            ]
        );
    }
}
