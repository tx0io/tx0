//! `tx0 mcp`: a tool server for coding agents, speaking the Model Context Protocol over
//! standard input and output.
//!
//! The tools work on the tree the server was started for: `check_changed` reports what the
//! agent introduced in its session (see [`server_session`]) or since a git revision,
//! `check` reports findings, `check_text` checks content that is not saved yet, `fix`
//! applies or previews fixes by finding id, `explain` says why a finding matters and shows
//! the corrected code, `suppress` writes a suppression comment, `rules_for` lists the rules
//! that run on a file, `rules` lists all rules and `status` summarizes the last check and
//! the session. When a tx0 server and a token are configured, `server_status` says what
//! the server holds for the project. Results come as structured content and as text in the agent format, which is
//! what clients show the model.
//!
//! When a session starts, the server records the commit the tree is at and the files that
//! are already changed, with their findings, so that `check_changed` leaves out what was
//! there before the agent began. A server that starts again soon after, as after a
//! reconnect or a restart of the client, takes up the session of the one before.
//! Every call works on the current state of the files; the checker stays in memory between
//! calls, and unchanged files come from the cache, so an agent can call `check` after every
//! edit.
//!
//! Between calls the server keeps the index of the tree in memory and, where the system
//! can, learns from change notifications which files changed, so a call looks at those
//! files only instead of the whole tree. Analyses stay in the checker's memory; the cache on
//! disk is opened only when many files have no analysis in memory, as on the first call or
//! after switching branches, because opening it costs more than analysing a few files. The
//! contents of files with findings are kept, up to a budget, while they do not change.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread::JoinHandle;

use tx0_check::Checker;
use tx0_config::Config;
use tx0_diagnostics::{
    AgentReport, Finding, LineIndex, Severity, SourceTexts, Sources, Status, Summary, edit_hunks_indexed,
    finding_ids,
};
use tx0_fingerprint::Fingerprint;
use tx0_index::{Entry, Index};
use tx0_json::Value;
use tx0_json::build::{self as json, count, num, obj, text};
use tx0_rpc::{Error as RpcError, LineReader, Message, codes, write_line_framed};

use crate::certainty::{self, Certainty};
use crate::check::{Checked, Tree, server_checker};
use crate::introduced::{self, Introduced};
use crate::report::{Format, Options, Since};
use crate::session::{FileBase, Session, Source};
use crate::watched::{Watched, changed_paths};
use crate::{Context, Error, State, Target, within};

/// Files without an analysis in memory above which a call opens the cache on disk.
const UNSEEN_FOR_STORE: usize = 16;

const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "tx0 is a static analyzer. After editing files, call `check_changed`: it reports the problems your changes introduced since this session started (not since the last commit), each with an id, a one-line why and a fix where one is known; problems that were there before are left out and are not yours to fix unless asked. Findings under hints are less certain. Apply a fix with `fix` (id), see why and the corrected code with `explain` (id), and if a finding is wrong or intended, call `suppress` (id, reason) instead of writing suppression comments yourself. `rules_for` lists the rules that run on a file. For content not saved yet, use `check_text`.";

/// Rules `rules` lists per call by default, and at most.
const RULES_LIMIT: usize = 50;
const RULES_LIMIT_MAX: usize = 200;

/// Files already changed when the server starts whose findings it records, at most; the
/// others are compared with the commit.
const SNAPSHOT_LIMIT: usize = 500;
/// The diff of a fix is left out of a finding when one of its lines is longer than this.
const DIFF_LINE_BYTES: usize = 4096;

/// Serves requests until the input ends.
///
/// # Errors
///
/// When reading the input or writing the output fails.
pub fn serve(
    root: &Path,
    context: &Context,
    input: impl BufRead,
    output: &mut dyn Write,
) -> Result<(), Error> {
    let root = tx0_sys::path::canonicalize(root).map_err(|e| Error::Io(root.to_owned(), e))?;
    let io = |e| Error::Io(PathBuf::from("<mcp>"), e);
    let remote = crate::remote::Status::configured(&root);
    let state = State::for_root(&root, context);
    let (session, resumed) = server_session(&state);
    let snapshot = (!resumed).then(|| start_snapshot(&root, context, &session));
    let server = Server {
        root,
        context,
        checker: server_checker(),
        live: RefCell::new(None),
        seen: RefCell::default(),
        remote,
        session,
        snapshot: Mutex::new(snapshot),
        session_file: session_file(&state),
    };
    let mut reader = LineReader::new(input);
    while let Some(line) = reader.read().map_err(io)? {
        let started = std::time::Instant::now();
        let reply = match Message::parse(&line) {
            Err(error) => Some(Message::Response { id: None, result: Err(error) }),
            Ok(Message::Request { id, method, params }) => {
                Some(Message::Response { id: Some(id), result: server.handle(&method, params.as_ref()) })
            }
            // Notifications such as `notifications/initialized` need no answer.
            Ok(Message::Notification { .. } | Message::Response { .. }) => None,
        };
        if let Some(reply) = reply {
            write_line_framed(&mut &mut *output, &reply.to_json()).map_err(io)?;
        }
        crate::release_after(started);
    }
    Ok(())
}

struct Server<'a> {
    root: PathBuf,
    context: &'a Context,
    checker: Checker,
    session: Session,
    /// The recording of the session's start, until a tool waits for it.
    snapshot: Mutex<Option<JoinHandle<()>>>,
    /// The record of the session for the next server, whose time each tool call renews.
    session_file: PathBuf,
    /// The index kept current between calls, from the first call on.
    live: RefCell<Option<Live>>,
    seen: RefCell<Seen>,
    /// The tx0 server of the project, when one and a token are configured.
    remote: Option<crate::remote::Status>,
}

/// The index of the tree in memory, and how it learns about changes.
struct Live {
    index: Index,
    state: State,
    /// `None` where the system cannot watch the tree: then every call refreshes all of it.
    watched: Option<Watched>,
}

/// What the checker holds in memory: the content of each file it analysed, under the
/// configuration it analysed them with.
#[derive(Default)]
struct Seen {
    config: Option<Config>,
    files: HashMap<String, Fingerprint>,
}

/// What a tool returns: text for the model and, for some tools, structured content.
struct Reply {
    text: String,
    structured: Option<Value>,
}

impl Reply {
    fn text(text: String) -> Self {
        Self { text, structured: None }
    }
}

impl Server<'_> {
    fn handle(&self, method: &str, params: Option<&Value>) -> Result<Value, RpcError> {
        match method {
            "initialize" => {
                let asked = params.and_then(|p| p.get("protocolVersion")).and_then(Value::as_str);
                let version = asked.filter(|v| PROTOCOL_VERSIONS.contains(v)).unwrap_or(PROTOCOL_VERSIONS[0]);
                Ok(obj(vec![
                    ("protocolVersion", text(version)),
                    ("capabilities", obj(vec![("tools", obj(vec![("listChanged", Value::Bool(false))]))])),
                    (
                        "serverInfo",
                        obj(vec![("name", text("tx0")), ("version", text(env!("CARGO_PKG_VERSION")))]),
                    ),
                    ("instructions", text(INSTRUCTIONS)),
                ]))
            }
            "ping" => Ok(obj(Vec::new())),
            "tools/list" => Ok(obj(vec![("tools", tools(self.remote.is_some()))])),
            "tools/call" => {
                renew(&self.session_file);
                let params = params.ok_or_else(|| RpcError::new(codes::INVALID_PARAMS, "missing params"))?;
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let empty = Value::Object(Vec::new());
                let arguments = params.get("arguments").unwrap_or(&empty);
                if arguments.as_object().is_none() {
                    return Err(RpcError::new(codes::INVALID_PARAMS, "arguments must be an object"));
                }
                let args = Args(arguments);
                let outcome = match name {
                    "check_changed" => self.check_changed(&args),
                    "rules_for" => self.rules_for(&args),
                    "check" => self.check(&args),
                    "check_text" => self.check_text(&args),
                    "fix" => self.fix(&args),
                    "explain" => self.explain(&args),
                    "suppress" => self.suppress(&args),
                    "rules" => self.rules(&args),
                    "status" => self.status(),
                    "metrics" => self.metrics(&args),
                    "coverage" => self.coverage(&args),
                    "gate" => self.gate(&args),
                    "server_status" if self.remote.is_some() => self.server_status(&args),
                    _ => return Err(RpcError::new(codes::INVALID_PARAMS, format!("unknown tool `{name}`"))),
                };
                // Failures of a tool are results the agent should see, not protocol errors.
                let (reply, is_error) = match outcome {
                    Ok(reply) => (reply, false),
                    Err(message) => (Reply::text(message), true),
                };
                let mut result = vec![
                    (
                        "content",
                        Value::Array(vec![obj(vec![("type", text("text")), ("text", text(&reply.text))])]),
                    ),
                    ("isError", Value::Bool(is_error)),
                ];
                if let Some(structured) = reply.structured {
                    result.push(("structuredContent", structured));
                }
                Ok(obj(result))
            }
            _ => Err(RpcError::new(codes::METHOD_NOT_FOUND, format!("unknown method `{method}`"))),
        }
    }

    /// Waits until the start of the session is recorded.
    fn wait_for_snapshot(&self) {
        let handle = self.snapshot.lock().ok().and_then(|mut slot| slot.take());
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }

    /// The tree as `check_changed` checks it: with the security hints of the checks of an
    /// agent's own changes, as the hook.
    fn agent_tree(&self) -> Result<Tree<'_>, String> {
        Tree::open(&self.root, &self.checker, self.context, &crate::check::Choice::default().for_agent())
            .map_err(|e| describe(&e))
    }

    fn tree(&self) -> Result<Tree<'_>, String> {
        Tree::open(&self.root, &self.checker, self.context, &crate::check::Choice::default())
            .map_err(|e| describe(&e))
    }

    /// The tree without the cache on disk, for calls whose analyses are in memory or that
    /// need the configuration only.
    fn tree_in_memory(&self) -> Result<Tree<'_>, String> {
        Tree::open_in_memory(&self.root, &self.checker, self.context, &crate::check::Choice::default())
            .map_err(|e| describe(&e))
    }

    /// Brings the index in memory up to date: on the first call by reading the tree, later
    /// with the files the system reported as changed.
    fn refresh(&self, live: &mut Option<Live>) -> Result<(), String> {
        let io = |e: std::io::Error| format!("{}: {e}", self.root.display());
        let options = crate::check::index_options();
        let Some(current) = live else {
            let state = State::for_root(&self.root, self.context);
            // Watched before the tree is read, so that no change in between is missed.
            let watched = Watched::start(&self.root).ok();
            let mut index = state.load();
            let changes = index.refresh_with(&self.root, &state.probe, options).map_err(io)?;
            if !changes.is_empty() || changes.read > 0 {
                state.save(&index).map_err(|e| describe(&e))?;
            }
            *live = Some(Live { index, state, watched });
            return Ok(());
        };
        let batch = current.watched.as_mut().and_then(|w| w.watcher.pending().ok()).map(changed_paths);
        let changes = match (batch, &mut current.watched) {
            (Some((paths, false)), _) if paths.is_empty() => return Ok(()),
            (Some((paths, false)), Some(watched)) => {
                current.index.refresh_paths(&mut watched.scope, &paths).map_err(io)?
            }
            (batch, watched) => {
                // New directories, moved trees, changed ignore rules, or no watcher: look at
                // everything again.
                if let (Some(_), Some(watched)) = (batch, watched) {
                    // What cannot be watched now is tried again at the next structural change.
                    let _ = watched.rewatch();
                }
                current.index.refresh_with(&self.root, &current.state.probe, options).map_err(io)?
            }
        };
        if !changes.is_empty() || changes.read > 0 {
            current.state.save(&current.index).map_err(|e| describe(&e))?;
        }
        Ok(())
    }

    /// Takes the files the server wrote itself into the index in memory at once. The system
    /// may report the change later than the next call comes, or not at all for a change
    /// right after watching started, as `FSEvents` on macOS does.
    fn wrote(&self, paths: &[String]) -> Result<(), String> {
        let mut live = self.live.borrow_mut();
        let Some(current) = live.as_mut() else { return Ok(()) };
        let Some(watched) = current.watched.as_mut() else { return Ok(()) };
        let changes = current
            .index
            .refresh_paths(&mut watched.scope, paths)
            .map_err(|e| format!("{}: {e}", self.root.display()))?;
        if !changes.is_empty() || changes.read > 0 {
            current.state.save(&current.index).map_err(|e| describe(&e))?;
        }
        Ok(())
    }

    /// Checks the files within `scope` (all for an empty scope) as `tx0 check` does, from the
    /// index in memory.
    fn checked(&self, scope: &[String]) -> Result<(Tree<'_>, Checked), String> {
        let mut live = self.live.borrow_mut();
        self.refresh(&mut live)?;
        let index = &live.as_ref().expect("refreshed above").index;
        let scoped: Vec<Entry>;
        let files = if scope.is_empty() {
            index.entries()
        } else {
            scoped = index.entries().iter().filter(|e| within(scope, &e.path)).cloned().collect();
            &scoped
        };
        let mut seen = self.seen.borrow_mut();
        let mut tree = self.tree_in_memory()?;
        if seen.config.as_ref() != Some(&tree.config) {
            seen.files.clear();
            seen.config = Some(tree.config.clone());
        }
        let unseen = files.iter().filter(|e| seen.files.get(&e.path) != Some(&e.content)).count();
        if unseen > UNSEEN_FOR_STORE {
            tree = self.tree()?;
        }
        let checked = tree.check_files(files, index.entries(), scope).map_err(|e| describe(&e))?;
        seen.files.extend(files.iter().map(|e| (e.path.clone(), e.content)));
        Ok((tree, checked))
    }

    /// A path of the tree from a tool argument: relative to the root, or absolute within it.
    fn relative(&self, path: &str) -> Result<String, String> {
        let path = Path::new(path);
        // The root is canonical; an absolute path may reach it through a symbolic link.
        let canonical;
        let relative = if path.is_absolute() {
            let outside = || format!("{} is outside the tree {}", path.display(), self.root.display());
            if let Ok(inside) = path.strip_prefix(&self.root) {
                inside
            } else {
                canonical = tx0_sys::path::canonicalize(path).map_err(|_| outside())?;
                canonical.strip_prefix(&self.root).map_err(|_| outside())?
            }
        } else {
            path
        };
        let text = relative.to_str().ok_or("paths must be valid UTF-8")?.replace('\\', "/");
        let parts: Vec<&str> = text.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
        if parts.contains(&"..") {
            return Err(format!("{text}: paths may not leave the tree"));
        }
        Ok(parts.join("/"))
    }

    /// `check_changed`: what the agent introduced in the files changed since the session
    /// started (or since `since`).
    fn check_changed(&self, args: &Args<'_>) -> Result<Reply, String> {
        self.wait_for_snapshot();
        let since = args.string("since")?;
        let block = match args.string("block")? {
            Some(level) => Certainty::parse(&level)
                .ok_or_else(|| format!("unknown certainty `{level}`, expected high, medium or low"))?,
            None => Certainty::High,
        };
        let budget = args.integer("budget")?.unwrap_or(introduced::BUDGET);
        let filter = self.scope(args)?;
        let session_mode = since.is_none();
        let revision = since.clone().or_else(|| self.session.head()).unwrap_or_else(|| "HEAD".to_owned());
        let changed = crate::changes::Pending::start(&self.root, &revision, true)
            .and_then(crate::changes::Pending::finish)
            .map_err(|e| {
                format!("{e}; check_changed compares with git, so outside a repository call `check` instead")
            })?;
        let mut bases: BTreeMap<String, FileBase> = BTreeMap::new();
        let mut scope: Vec<String> = Vec::new();
        for path in changed.all() {
            if !crate::within(&filter, path)
                || !self.checker.packs().iter().any(|pack| pack.handles(path))
                || !self.root.join(path).is_file()
            {
                continue;
            }
            if session_mode && let Some(base) = self.session.get(path) {
                let now =
                    std::fs::read(self.root.join(path)).ok().map(|b| tx0_check::content_fingerprint(&b));
                if base.fingerprint.is_some() && base.fingerprint == now {
                    continue;
                }
                bases.insert(path.clone(), base);
            }
            scope.push(path.clone());
        }
        let tree = self.agent_tree()?;
        if scope.is_empty() {
            let text = if session_mode {
                "tx0: no files changed since the session started\n".to_owned()
            } else {
                format!("tx0: no files changed since {revision}\n")
            };
            return Ok(Reply {
                text,
                structured: Some(changed_json(
                    &tree,
                    &[],
                    &[],
                    &Introduced::default(),
                    0,
                    0,
                    &Sources::new(),
                )),
            });
        }
        let checked = tree.check(&scope).map_err(|e| describe(&e))?;
        let missing: Vec<String> = scope.iter().filter(|p| !bases.contains_key(*p)).cloned().collect();
        for (path, base) in crate::changes::bases_at(&tree, &revision, &missing) {
            let base = if session_mode { self.session.put(&path, base) } else { base };
            bases.insert(path, base);
        }
        let found = Introduced::of(
            &self.checker,
            &checked.all,
            |f| bases.get(&f.path).is_none_or(|base| !base.had(f)),
            block,
        );
        let rendered = introduced::render(
            &self.checker,
            &checked.all,
            &checked.ids,
            &found,
            &checked.sources(),
            budget,
            "check_changed with a larger budget",
        );
        let structured = changed_json(
            &tree,
            &checked.all,
            &checked.ids,
            &found,
            rendered.shown,
            scope.len(),
            &checked.sources(),
        );
        let mut text = rendered.text;
        for skipped in &checked.report.skipped {
            let _ = writeln!(text, "note: {}", skipped.note());
        }
        for note in crate::report::templated_notes(&checked) {
            let _ = writeln!(text, "note: {note}");
        }
        Ok(Reply { text, structured: Some(structured) })
    }

    /// `rules_for`: the rules that run on a file, briefly.
    fn rules_for(&self, args: &Args<'_>) -> Result<Reply, String> {
        let path = self.relative(&args.required("path")?)?;
        let tree = self.tree()?;
        let pack = self.checker.packs().iter().find(|pack| pack.handles(&path));
        let mut text = String::new();
        let mut items = Vec::new();
        if let Some(pack) = pack {
            for rule in &pack.rules {
                let info = rule.info();
                let Some(effective) =
                    tx0_config::resolve_rule(self.checker.catalog(), &tree.config, &path, &info.id)
                else {
                    continue;
                };
                if !effective.enabled() {
                    continue;
                }
                let certainty = certainty::of_rule(&self.checker, &info.id).0;
                let _ = writeln!(
                    text,
                    "{} {} {} {}",
                    info.id,
                    effective.level.as_str(),
                    certainty.as_str(),
                    info.summary
                );
                items.push(obj(vec![
                    ("id", json::text(&info.id)),
                    ("level", json::text(effective.level.as_str())),
                    ("certainty", json::text(certainty.as_str())),
                ]));
            }
        }
        let header = match pack {
            None => format!("no rule runs on {path}: tx0 does not check its language\n"),
            Some(pack) => format!(
                "{} {} on {path} ({}, tier {}); id level certainty summary:\n",
                items.len(),
                crate::console::noun(items.len(), "rule runs", "rules run"),
                pack.language.name,
                tree.config.tier.as_str()
            ),
        };
        Ok(Reply {
            text: header + &text,
            structured: Some(obj(vec![("path", json::text(&path)), ("rules", Value::Array(items))])),
        })
    }

    fn check(&self, args: &Args<'_>) -> Result<Reply, String> {
        let mut scope = Vec::new();
        for path in args.strings("paths")? {
            let path = self.relative(&path)?;
            if path.is_empty() {
                scope.clear();
                break;
            }
            // A path that names nothing would check nothing, and "no findings" would read as
            // a pass.
            if !self.root.join(&path).exists() {
                return Err(format!(
                    "`{path}` is not in the tree {}; paths are relative to it",
                    self.root.display()
                ));
            }
            scope.push(path);
        }
        scope.sort();
        scope.dedup();
        let since = match (args.bool("changed")?, args.string("since")?) {
            (true, Some(_)) => return Err("`changed` and `since` exclude each other".into()),
            (true, None) => Some(Since::Head),
            (false, revision) => revision.map(Since::Revision),
        };
        let options = Options {
            format: Format::Agent,
            since,
            new: args.bool("new")?,
            baseline: args.string("baseline")?,
            delta: args.bool("delta")?,
            level: args
                .string("level")?
                .map(|l| {
                    crate::report::level(&l)
                        .map_err(|_| format!("unknown level `{l}`, expected note, warning or error"))
                })
                .transpose()?,
            choice: crate::check::Choice::default(),
            max: args.integer("max_findings")?,
        };
        let (tree, checked) = if options.since.is_some() {
            let tree = self.tree()?;
            let checked = crate::report::check(&tree, &scope, &options).map_err(|e| describe(&e))?;
            (tree, checked)
        } else {
            self.checked(&scope)?
        };
        let outcome = crate::report::select(&tree, &checked, &options).map_err(|e| describe(&e))?;
        let report = crate::report::render(&tree, &checked, &outcome, Format::Agent);
        let shown: Vec<&Finding> = outcome.shown.iter().map(|&i| &checked.all[i]).collect();
        let ids: Vec<&str> = outcome.shown.iter().map(|&i| checked.ids[i].as_str()).collect();
        let mut structured = vec![
            ("summary", summary_json(&outcome.summary)),
            ("findings", findings_json(&shown, &ids, outcome.status.as_deref(), &checked.sources())),
        ];
        if options.delta {
            let gone = outcome.gone.iter().map(|g| {
                obj(vec![
                    ("id", text(&g.id)),
                    ("rule", text(&g.rule)),
                    ("path", text(&g.path)),
                    ("line", num(g.line)),
                    ("column", num(g.column)),
                    ("message", text(&g.message)),
                ])
            });
            structured.push(("fixed", Value::Array(gone.collect())));
        }
        Ok(Reply { text: report, structured: Some(obj(structured)) })
    }

    fn check_text(&self, args: &Args<'_>) -> Result<Reply, String> {
        let path = self.relative(&args.required("path")?)?;
        let content = args.required("text")?;
        // Unsaved content is new to the cache on disk; repeated content is in memory.
        let tree = self.tree_in_memory()?;
        let Some(report) = tree.check_text(&path, &content) else {
            let summary = Summary::default();
            return Ok(Reply {
                text: format!("tx0: no findings; no rule runs on {path}\n"),
                structured: Some(obj(vec![
                    ("summary", summary_json(&summary)),
                    ("findings", Value::Array(Vec::new())),
                ])),
            });
        };
        tree.sync();
        let findings = crate::check::merged(report.findings, report.problems);
        let ids = finding_ids(&findings);
        let masked = tx0_diagnostics::mask_secrets(&content, &findings);
        let shown = masked.as_deref().unwrap_or(&content);
        let sources: Sources<'_> = [(path.as_str(), shown)].into_iter().collect();
        let mut summary = Summary::of(&findings);
        // As `check` does: a file with thousands of findings gives the first ones and the count.
        let limit = args.integer("max_findings")?.unwrap_or(crate::report::AGENT_LIMIT);
        let kept = if limit == 0 { findings.len() } else { findings.len().min(limit) };
        if kept < findings.len() {
            summary.omitted = findings.len() - kept;
            summary.limit = limit;
        }
        let (findings, ids) = (&findings[..kept], &ids[..kept]);
        let mut out = tx0_diagnostics::agent(&AgentReport {
            summary: &summary,
            findings,
            ids,
            status: None,
            gone: &[],
            sources: &sources,
        });
        let mut members = vec![("summary", summary_json(&summary))];
        if report.syntax_errors > 0 {
            // Findings stop being reliable where the parse goes wrong, so "no findings" would
            // read as clean when it is not.
            let first = first_syntax_error(&self.checker, &path, &content);
            let note = match first {
                Some(line) => format!(
                    "{path} does not parse: the first syntax error is on line {line}; findings from there on may be missing, so the content is not known to be clean"
                ),
                None => crate::report::incomplete(&path),
            };
            let _ = writeln!(out, "note: {note}");
            members.push((
                "syntax_errors",
                obj(vec![
                    ("count", count(report.syntax_errors)),
                    ("first_line", first.map_or(Value::Null, num)),
                    ("note", text(&note)),
                ]),
            ));
        }
        let refs: Vec<&Finding> = findings.iter().collect();
        let id_refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        members.insert(1, ("findings", findings_json(&refs, &id_refs, None, &sources)));
        let structured = obj(members);
        Ok(Reply { text: out, structured: Some(structured) })
    }

    fn fix(&self, args: &Args<'_>) -> Result<Reply, String> {
        let mut ids = args.strings("ids")?;
        ids.extend(args.string("id")?);
        // Fixing everything rewrites files the agent has not looked at; that is a command a
        // person runs on purpose (`tx0 fix`), not a tool call.
        if ids.is_empty() {
            return Err("name the finding to fix: `id` takes an id from `check_changed` or `check`".into());
        }
        let scope = Vec::new();
        let apply = args.bool_or("apply", true)?;
        let options = crate::fix::Options {
            unsafe_too: false,
            dry_run: !apply,
            diff: true,
            ids: ids.iter().map(String::as_str).collect(),
            named_safe_only: !args.bool("unsafe")?,
            unsafe_flag: "unsafe: true",
        };
        let tree = self.tree()?.with_recorded_rules(&options.ids);
        let target = Target { root: self.root.clone(), scope };
        let fixed = crate::fix::compute(&tree, &target, &options).map_err(|e| describe(&e))?;
        if apply {
            crate::fix::write(&tree, &fixed).map_err(|e| describe(&e))?;
            let written: Vec<String> = fixed.counts.keys().cloned().collect();
            self.wrote(&written)?;
        }
        let diff = fixed.diff();
        let (n, files) = (fixed.total(), fixed.counts.len());
        // `applied` says that files were written: a call that wrote nothing is no success.
        let applied = apply && n > 0;
        let mut out = if n == 0 {
            let why = if !fixed.needs_unsafe.is_empty() && fixed.needs_unsafe.len() == fixed.skipped.len() {
                "the only fixes may change behaviour; call again with unsafe: true if the diff below is right"
            } else {
                "see why below"
            };
            format!("no fix applied: {why}\n")
        } else {
            let verb = if apply {
                "applied"
            } else {
                "would be applied; call again without apply: false to write them"
            };
            format!(
                "{n} {} {verb} in {files} {}\n",
                crate::console::noun(n, "fix", "fixes"),
                crate::console::noun(files, "file", "files")
            )
        };
        for (id, reason) in &fixed.skipped {
            let _ = writeln!(out, "not fixed: {id}: {reason}");
        }
        out.push_str(&diff);
        let reason = if applied {
            Value::Null
        } else if n > 0 {
            text("apply: false only previews")
        } else if !fixed.needs_unsafe.is_empty() && fixed.needs_unsafe.len() == fixed.skipped.len() {
            text("needs unsafe: the fixes may change behaviour; call again with unsafe: true")
        } else {
            text("no fix could be applied; see skipped")
        };
        let structured = obj(vec![
            ("applied", Value::Bool(applied)),
            ("reason", reason),
            ("needs_unsafe", Value::Array(fixed.needs_unsafe.iter().map(|id| text(id)).collect())),
            ("fixes", count(fixed.total())),
            (
                "files",
                Value::Array(
                    fixed
                        .counts
                        .iter()
                        .map(|(p, n)| obj(vec![("path", text(p)), ("fixes", count(*n))]))
                        .collect(),
                ),
            ),
            ("ids", Value::Array(fixed.applied.iter().map(|id| text(id)).collect())),
            (
                "skipped",
                Value::Array(
                    fixed
                        .skipped
                        .iter()
                        .map(|(id, reason)| obj(vec![("id", text(id)), ("reason", text(reason))]))
                        .collect(),
                ),
            ),
            ("diff", text(&diff)),
        ]);
        Ok(Reply { text: out, structured: Some(structured) })
    }

    fn explain(&self, args: &Args<'_>) -> Result<Reply, String> {
        match (args.string("rule")?, args.string("id")?, args.string("path")?) {
            (Some(_), Some(_), _) => Err("give `rule` or `id`, not both".into()),
            (Some(rule), None, path) => {
                let mut card = crate::explain::rule_card(&self.checker, &rule).map_err(|e| describe(&e))?;
                if let Some(path) = path {
                    let path = self.relative(&path)?;
                    card.push_str(
                        &crate::check::why_with(&self.checker, &self.root, &rule, &path)
                            .map_err(|e| describe(&e))?,
                    );
                }
                Ok(Reply::text(card))
            }
            (None, Some(id), _) => {
                let tree = self.tree()?.with_recorded_rules(&[id.as_str()]);
                if args.bool("verbose")? {
                    return Ok(Reply::text(
                        crate::explain::finding_card(&tree, &id).map_err(|e| describe(&e))?,
                    ));
                }
                Ok(Reply::text(crate::explain::short_card(&tree, &id).map_err(|e| describe(&e))?))
            }
            (None, None, _) => {
                Err("give `rule` (such as tx0/go:self-assignment) or `id` (of a finding)".into())
            }
        }
    }

    fn suppress(&self, args: &Args<'_>) -> Result<Reply, String> {
        let id = args.required("id")?;
        let reason = args.required("reason")?;
        let until = args.string("until")?;
        let tree = self.tree()?.with_recorded_rules(&[id.as_str()]);
        let done =
            crate::suppress::suppress(&tree, &id, &reason, until.as_deref()).map_err(|e| describe(&e))?;
        self.wrote(std::slice::from_ref(&done.path))?;
        Ok(Reply {
            text: format!("suppressed {} at {}:{}: {}\n", done.id, done.path, done.line, done.comment),
            structured: Some(obj(vec![
                ("id", text(&done.id)),
                ("path", text(&done.path)),
                ("line", num(done.line)),
                ("comment", text(&done.comment)),
            ])),
        })
    }

    /// `rules`: the installed rules, filtered and a page at a time. With a path, only those
    /// that run on it unless `all` is given; there are thousands, which no answer can hold.
    fn rules(&self, args: &Args<'_>) -> Result<Reply, String> {
        let path = args.string("path")?.map(|p| self.relative(&p)).transpose()?;
        let all = args.bool("all")?;
        let tier = args
            .string("tier")?
            .map(|t| {
                tx0_config::Tier::parse(&t).ok_or_else(|| {
                    format!("unknown tier `{t}`, expected default, recommended, strict or all")
                })
            })
            .transpose()?;
        let level = args.string("level")?;
        if let Some(level) = &level
            && !["error", "warning", "note"].contains(&level.as_str())
        {
            return Err(format!("unknown level `{level}`, expected error, warning or note"));
        }
        let pack = args.string("pack")?.map(|p| tx0_config::packs::normalize_pattern(&p)).transpose()?;
        let query: Vec<String> =
            args.string("query")?.unwrap_or_default().split_whitespace().map(str::to_lowercase).collect();
        let limit = args.integer("limit")?.unwrap_or(RULES_LIMIT).clamp(1, RULES_LIMIT_MAX);
        let offset = args.integer("offset")?.unwrap_or(0);
        let filter = crate::check::RuleFilter { pack, ..crate::check::RuleFilter::default() };
        let rows = crate::check::rule_rows(
            &self.checker,
            &self.root,
            path.as_deref(),
            &filter,
            &crate::check::Choice::default(),
        )
        .map_err(|e| describe(&e))?;
        let level_of = |row: &crate::check::RuleRow<'_>| row.level.unwrap_or(row.rule.level).as_str();
        let matching: Vec<&crate::check::RuleRow<'_>> = rows
            .iter()
            .filter(|row| all || row.runs != Some(false))
            .filter(|row| tier.is_none_or(|t| row.rule.tier == t))
            .filter(|row| level.as_deref().is_none_or(|l| level_of(row) == l))
            .filter(|row| {
                let (id, summary) = (row.rule.id.to_lowercase(), row.rule.summary.to_lowercase());
                query.iter().all(|word| id.contains(word) || summary.contains(word))
            })
            .collect();
        let total = matching.len();
        let page: Vec<&&crate::check::RuleRow<'_>> = matching.iter().skip(offset).take(limit).collect();
        let next = (offset + page.len() < total).then_some(offset + page.len());
        let what = match (&path, all) {
            (Some(path), false) => format!("that run on {path}"),
            (Some(path), true) => format!("installed, `runs` says whether each runs on {path}"),
            (None, _) => "installed".to_owned(),
        };
        let mut out = format!("{total} {} {what}", crate::console::noun(total, "rule", "rules"));
        if page.is_empty() {
            out.push('\n');
        } else {
            let _ = write!(out, "; {}-{} shown", offset + 1, offset + page.len());
            if let Some(next) = next {
                let _ = write!(out, "; the next with offset {next}");
            }
            out.push_str("; id tier level");
            if path.is_some() && all {
                out.push_str(" runs");
            }
            out.push_str(" summary:\n");
        }
        let mut items = Vec::with_capacity(page.len());
        for row in &page {
            let rule = row.rule;
            let runs = match row.runs {
                Some(true) if all => " runs",
                Some(false) if all => " off",
                _ => "",
            };
            let _ =
                writeln!(out, "{} {} {}{runs} {}", rule.id, rule.tier.as_str(), level_of(row), rule.summary);
            let mut members = vec![
                ("id", text(&rule.id)),
                ("pack", text(row.pack.id)),
                ("tier", text(rule.tier.as_str())),
                ("level", text(level_of(row))),
                ("depth", text(rule.depth.as_str())),
                ("summary", text(&rule.summary)),
            ];
            if let Some(runs) = row.runs {
                members.push(("runs", Value::Bool(runs)));
            }
            items.push(obj(members));
        }
        let structured = obj(vec![
            ("total", count(total)),
            ("offset", count(offset)),
            ("next_offset", next.map_or(Value::Null, count)),
            ("rules", Value::Array(items)),
        ]);
        Ok(Reply { text: out, structured: Some(structured) })
    }

    fn metrics(&self, args: &Args<'_>) -> Result<Reply, String> {
        let scope = self.scope(args)?;
        let tree = self.tree()?;
        let (text, structured) = crate::quality::metrics_tool(
            &tree,
            &scope,
            args.integer("top")?,
            args.string("sort")?.as_deref(),
            args.integer("max_files")?,
        )?;
        Ok(Reply { text, structured: Some(structured) })
    }

    fn gate(&self, args: &Args<'_>) -> Result<Reply, String> {
        let since = since(args)?;
        let tree = self.tree()?;
        let (text, structured) = crate::gate::tool(&tree, since.as_ref(), &args.strings("reports")?)?;
        Ok(Reply { text, structured: Some(structured) })
    }

    fn coverage(&self, args: &Args<'_>) -> Result<Reply, String> {
        let since = since(args)?;
        let tree = self.tree()?;
        let (text, structured) =
            crate::coverage::tool(&tree, &args.strings("reports")?, since.as_ref(), args.integer("top")?)?;
        Ok(Reply { text, structured: Some(structured) })
    }

    /// The paths of a tool call, relative to the root; empty for the whole tree.
    fn scope(&self, args: &Args<'_>) -> Result<Vec<String>, String> {
        let mut scope = Vec::new();
        for path in args.strings("paths")? {
            let path = self.relative(&path)?;
            if path.is_empty() {
                return Ok(Vec::new());
            }
            scope.push(path);
        }
        scope.sort();
        scope.dedup();
        Ok(scope)
    }

    fn status(&self) -> Result<Reply, String> {
        let tree = self.tree_in_memory()?;
        let state = State::for_root(&self.root, self.context);
        let last = crate::last::load(&state.last);
        let count =
            |level: Severity| last.as_ref().map_or(0, |l| l.iter().filter(|e| e.severity == level).count());
        let (errors, warnings, notes) =
            (count(Severity::Error), count(Severity::Warning), count(Severity::Note));
        // The record holds the last check of any configuration: of `--profile ci` run by
        // someone else, or of the hook. Its counts are shown with what they were made with,
        // and the project's gate is applied to them only when that is the project
        // configuration as it is now.
        let sources = crate::last::sources(&state.last).unwrap_or_default();
        let project = tree.source();
        let foreign: Vec<&crate::last::Source> = sources.iter().filter(|s| **s != project).collect();
        let gate = foreign.is_empty().then(|| tree.config.gate.failures(errors, warnings, notes));
        let made_with = if foreign.is_empty() {
            String::new()
        } else {
            let mut words: Vec<String> = sources.iter().map(|s| source_words(s, &project)).collect();
            words.dedup();
            format!(" (made with {}, not the project configuration)", words.join(" and "))
        };
        let config = self.root.join(crate::check::CONFIG_FILE);
        let mut out = format!("tx0 {} on {}\n", env!("CARGO_PKG_VERSION"), self.root.display());
        let _ = writeln!(
            out,
            "configuration: {}; tier {}",
            if config.is_file() { "tx0.toml" } else { "defaults (no tx0.toml)" },
            tree.config.tier.as_str()
        );
        if last.is_none() {
            out.push_str("no check yet; call `check`\n");
        } else {
            let verdict = match &gate {
                None => "gate not evaluated on it; call `check` for the project configuration".to_owned(),
                Some(gate) if gate.is_empty() => "gate passed".to_owned(),
                Some(gate) => format!("gate failed: {}", gate.join(", ")),
            };
            let _ = writeln!(
                out,
                "last check{made_with}: {errors} {}, {warnings} {}, {notes} {}; {verdict}",
                crate::console::noun(errors, "error", "errors"),
                crate::console::noun(warnings, "warning", "warnings"),
                crate::console::noun(notes, "note", "notes"),
            );
        }
        let head = self.session.head();
        let _ = writeln!(
            out,
            "session: since it started{}; check_changed blocks on high certainty",
            head.as_deref().map_or(String::new(), |h| format!(", at commit {}", &h[..h.len().min(12)]))
        );
        Ok(Reply {
            text: out,
            structured: Some(obj(vec![
                ("session_head", head.as_deref().map_or(Value::Null, text)),
                ("version", text(env!("CARGO_PKG_VERSION"))),
                ("root", text(&self.root.to_string_lossy())),
                ("configured", Value::Bool(config.is_file())),
                ("tier", text(tree.config.tier.as_str())),
                ("checked", Value::Bool(last.is_some())),
                ("errors", json::count(errors)),
                ("warnings", json::count(warnings)),
                ("notes", json::count(notes)),
                ("project_configuration", Value::Bool(last.is_some() && foreign.is_empty())),
                (
                    "made_with",
                    Value::Array(sources.iter().map(|s| text(&source_words(s, &project))).collect()),
                ),
                ("gate", gate.as_deref().map_or(Value::Null, gate_json)),
            ])),
        })
    }
}

impl Server<'_> {
    fn server_status(&self, args: &Args<'_>) -> Result<Reply, String> {
        let remote = self.remote.as_ref().ok_or("no tx0 server is configured")?;
        let branch = args.string("branch")?;
        let (text, structured) = remote.call(&self.root, branch.as_deref())?;
        Ok(Reply { text, structured: Some(structured) })
    }
}

/// What a check was made with, in words, for `status`.
fn source_words(source: &crate::last::Source, project: &crate::last::Source) -> String {
    match source.selection.as_deref() {
        _ if source == project => "the project configuration".to_owned(),
        Some("") => "the project configuration as tx0.toml was then".to_owned(),
        Some(selection) => selection.to_owned(),
        None => "a configuration not recorded".to_owned(),
    }
}

/// `changed` or `since` of a tool call, as `--changed` and `--since` take them.
fn since(args: &Args<'_>) -> Result<Option<(String, bool)>, String> {
    match (args.bool("changed")?, args.string("since")?) {
        (true, Some(_)) => Err("`changed` and `since` exclude each other".into()),
        (true, None) => Ok(Some(("HEAD".to_owned(), true))),
        (false, revision) => Ok(revision.map(|r| (r, false))),
    }
}

/// The structured content of `check_changed`: counts and the findings the text shows, each
/// with its place, its line and the diff of its fix, as the text has them.
fn changed_json(
    tree: &Tree<'_>,
    findings: &[Finding],
    ids: &[String],
    found: &Introduced,
    shown: usize,
    files: usize,
    sources: &dyn SourceTexts,
) -> Value {
    let blocking = found.blocking();
    // The findings shown are few and ranked across files; each file is read once.
    let mut texts: HashMap<&str, (String, LineIndex)> = HashMap::new();
    let items = found.items[..shown.min(found.items.len())].iter().map(|item| {
        let f = &findings[item.index];
        let id = &ids[item.index];
        let (source, index) = texts.entry(f.path.as_str()).or_insert_with(|| {
            let source = sources.text(&f.path).map(std::borrow::Cow::into_owned).unwrap_or_default();
            let index = LineIndex::new(&source);
            (source, index)
        });
        let at = |offset: u32| {
            let p = index.position(source, offset);
            (p.line + 1, p.column_utf8 + 1)
        };
        let (line, column) = at(f.span.start);
        let (end_line, end_column) = at(f.span.end);
        let line_text = tx0_diagnostics::source_line(source, index, f.span);
        obj(vec![
            ("id", text(id)),
            ("rule", text(&f.rule)),
            ("level", text(f.severity.as_str())),
            ("certainty", text(item.certainty.as_str())),
            ("blocking", Value::Bool(item.blocking)),
            ("path", text(&f.path)),
            ("line", num(line)),
            ("column", num(column)),
            ("end_line", num(end_line)),
            ("end_column", num(end_column)),
            ("source", line_text.as_deref().map_or(Value::Null, text)),
            ("message", text(&f.message)),
            ("why", text(&introduced::why(tree.checker, f))),
            ("fixable", Value::Bool(f.fix.is_some())),
            ("fix", fix_json(f, id, source, index)),
        ])
    });
    obj(vec![
        (
            "summary",
            obj(vec![
                ("files", count(files)),
                ("blocking", count(blocking)),
                ("hints", count(found.items.len() - blocking)),
                ("existing", count(found.existing)),
                ("omitted", count(found.items.len() - shown.min(found.items.len()))),
            ]),
        ),
        ("findings", Value::Array(items.collect())),
    ])
}

fn gate_json(failed: &[String]) -> Value {
    obj(vec![
        ("passed", Value::Bool(failed.is_empty())),
        ("failed", Value::Array(failed.iter().map(|f| text(f)).collect())),
    ])
}

fn summary_json(summary: &Summary) -> Value {
    let mut members = vec![
        ("findings", count(summary.total())),
        ("errors", count(summary.errors)),
        ("warnings", count(summary.warnings)),
        ("notes", count(summary.notes)),
        ("files", count(summary.files)),
        ("omitted", count(summary.omitted)),
    ];
    if let (Some(new), Some(fixed)) = (summary.new, summary.fixed) {
        members.push(("new", count(new)));
        members.push(("fixed", count(fixed)));
    }
    if let Some(known) = summary.known {
        members.push(("in_baseline", count(known)));
    }
    if let Some(gate) = &summary.gate {
        members.push(("gate", gate_json(gate)));
    }
    obj(members)
}

fn findings_json(
    findings: &[&Finding],
    ids: &[&str],
    status: Option<&[Status]>,
    sources: &dyn SourceTexts,
) -> Value {
    // The findings shown are few; the text of one file is held at a time, for fixes' diffs.
    let mut current: Option<(&str, String, LineIndex)> = None;
    let items = findings.iter().enumerate().map(|(i, f)| {
        if current.as_ref().is_none_or(|(path, ..)| *path != f.path) {
            let source = sources.text(&f.path).map(std::borrow::Cow::into_owned).unwrap_or_default();
            let index = LineIndex::new(&source);
            current = Some((&f.path, source, index));
        }
        let (_, source, index) = current.as_ref().expect("set above");
        let at = |offset: u32| {
            let p = index.position(source, offset);
            (p.line + 1, p.column_utf8 + 1)
        };
        let (line, column) = at(f.span.start);
        let (end_line, end_column) = at(f.span.end);
        let mut members = vec![
            ("id", text(ids.get(i).copied().unwrap_or(""))),
            ("rule", text(&f.rule)),
            ("severity", text(f.severity.as_str())),
            ("path", text(&f.path)),
            ("line", num(line)),
            ("column", num(column)),
            ("end_line", num(end_line)),
            ("end_column", num(end_column)),
            ("message", text(&f.message)),
            ("notes", Value::Array(f.notes.iter().map(|n| text(n)).collect())),
            (
                "labels",
                Value::Array(
                    f.labels
                        .iter()
                        .map(|l| {
                            let (line, column) = at(l.span.start);
                            obj(vec![
                                ("line", num(line)),
                                ("column", num(column)),
                                ("message", text(&l.message)),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("fix", fix_json(f, ids.get(i).copied().unwrap_or(""), source, index)),
        ];
        if let Some(status) = status.and_then(|s| s.get(i)) {
            members.push(("status", text(status.as_str())));
        }
        obj(members)
    });
    Value::Array(items.collect())
}

/// The one-based line of the first syntax error the language of `path` finds in `text`.
fn first_syntax_error(checker: &Checker, path: &str, text: &str) -> Option<u32> {
    let pack = checker.packs().iter().find(|pack| pack.handles(path))?;
    let tree = (pack.parse)(text.as_bytes());
    let start = tree.errors().iter().map(|e| e.range.start).min()?;
    Some(LineIndex::new(text).line_column(start).0 + 1)
}

/// The fix of a finding with its diff, or null.
fn fix_json(finding: &Finding, id: &str, source: &str, index: &LineIndex) -> Value {
    finding.fix.as_ref().map_or(Value::Null, |fix| {
        let diff = edit_hunks_indexed(source, index, &fix.edits, 0).unwrap_or_default();
        let mut members = vec![
            ("applicability", text(fix.applicability.as_str())),
            ("description", text(&fix.description)),
        ];
        // A fix on a minified line would repeat the whole line twice per finding.
        if diff.lines().any(|line| line.len() > DIFF_LINE_BYTES) {
            members.push(("diff", text("")));
            members.push((
                "diff_omitted",
                text(&format!("lines too long to show; tx0 fix --finding {id} --dry-run --diff")),
            ));
        } else {
            members.push(("diff", text(&diff)));
        }
        obj(members)
    })
}

/// The arguments of a tool call, checked for their types.
struct Args<'a>(&'a Value);

impl Args<'_> {
    fn string(&self, name: &str) -> Result<Option<String>, String> {
        match self.0.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(format!("`{name}` must be a string")),
        }
    }

    fn required(&self, name: &str) -> Result<String, String> {
        self.string(name)?.ok_or_else(|| format!("`{name}` is required"))
    }

    fn bool(&self, name: &str) -> Result<bool, String> {
        match self.0.get(name) {
            None | Some(Value::Null) => Ok(false),
            Some(Value::Bool(b)) => Ok(*b),
            Some(_) => Err(format!("`{name}` must be true or false")),
        }
    }

    fn bool_or(&self, name: &str, default: bool) -> Result<bool, String> {
        match self.0.get(name) {
            None | Some(Value::Null) => Ok(default),
            Some(Value::Bool(b)) => Ok(*b),
            Some(_) => Err(format!("`{name}` must be true or false")),
        }
    }

    fn integer(&self, name: &str) -> Result<Option<usize>, String> {
        match self.0.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => value
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .map(Some)
                .ok_or_else(|| format!("`{name}` must be a whole number, 0 or more")),
        }
    }

    fn strings(&self, name: &str) -> Result<Vec<String>, String> {
        match self.0.get(name) {
            None | Some(Value::Null) => Ok(Vec::new()),
            // A single string is taken as a list of one, as models often send it.
            Some(Value::String(s)) => Ok(vec![s.clone()]),
            Some(Value::Array(items)) => items
                .iter()
                .map(|item| {
                    item.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| format!("`{name}` must be a list of strings"))
                })
                .collect(),
            Some(_) => Err(format!("`{name}` must be a list of strings")),
        }
    }
}

fn describe(error: &Error) -> String {
    error.to_string().trim_end().to_owned()
}

/// The tools with their input and output schemas.
fn tools(server: bool) -> Value {
    let parse = |schema: &str| tx0_json::parse(schema).expect("the schemas are valid JSON");
    let tool = |name: &str, description: &str, input: &str, output: Option<&str>| {
        let mut members =
            vec![("name", text(name)), ("description", text(description)), ("inputSchema", parse(input))];
        if let Some(output) = output {
            members.push(("outputSchema", parse(output)));
        }
        obj(members)
    };
    let mut tools = vec![
        tool(
            "check_changed",
            "Report what your changes introduced: findings in the files changed since this session started, which a server restarted within 12 hours takes up (or since the git revision `since`) that those files did not have before. The session start is not the last commit: `check` with `changed: true` and `tx0 check --changed` compare with the last commit, and so does this tool with `since: \"HEAD\"`. Ranked, blocking findings first and less certain ones as hints; each with an id, line and column, the source line, a one-line why and the fix as a diff when known, as many as fit in `budget` tokens. Call it after editing.",
            CHECK_CHANGED_INPUT,
            Some(CHECK_CHANGED_OUTPUT),
        ),
        tool(
            "rules_for",
            "List the rules that run on a file, one line each: id, level, certainty, what it finds.",
            r#"{"type":"object","properties":{"path":{"type":"string","description":"a file relative to the root"}},"required":["path"],"additionalProperties":false}"#,
            Some(
                r#"{"type":"object","properties":{"path":{"type":"string"},"rules":{"type":"array","items":{"type":"object","properties":{"id":{"type":"string"},"level":{"type":"string"},"certainty":{"type":"string","enum":["high","medium","low"]}},"required":["id","level","certainty"]}}},"required":["path","rules"]}"#,
            ),
        ),
        tool(
            "check",
            "Check the tree and report findings: a summary line, then findings grouped by file, each with an id, line:column, level, rule, message, the source line, and its fix as a diff when one is known. Use `changed: true` after editing to see only what your uncommitted changes introduced.",
            CHECK_INPUT,
            Some(REPORT_OUTPUT),
        ),
        tool(
            "check_text",
            "Check content that is not saved yet, as if it were the file at `path`. Returns the findings of that content in the same form as `check`, and says when the content does not parse and from which line on findings may be missing.",
            r#"{"type":"object","properties":{"path":{"type":"string","description":"the file the content belongs to, relative to the root"},"text":{"type":"string","description":"the whole content of the file"},"max_findings":{"type":"integer","minimum":0,"description":"show at most this many findings (default 50, 0 for all)"}},"required":["path","text"]}"#,
            Some(REPORT_OUTPUT),
        ),
        tool(
            "fix",
            "Apply the safe fix of a finding named by id and return the diff. A fix that may change behaviour is applied only with `unsafe: true`; without it, the answer is `applied: false` with the ids in `needs_unsafe` and the diff of each in `skipped`. With `ids`, an id that names no finding is listed in `skipped` and the others are applied. `apply: false` only previews.",
            r#"{"type":"object","properties":{"id":{"type":"string","description":"the id of a finding, as check_changed or check reports it"},"ids":{"type":"array","items":{"type":"string"},"description":"several ids instead of one"},"apply":{"type":"boolean","description":"false only previews the diff; true by default"},"unsafe":{"type":"boolean","description":"also apply a fix that may change behaviour"}},"additionalProperties":false}"#,
            Some(FIX_OUTPUT),
        ),
        tool(
            "explain",
            "Explain a finding by id: why it matters in one line, the corrected code as a diff when there is a fix, and how to suppress it; `verbose` adds the card of its rule. Or describe a rule: what it finds, tier, level, certainty, configuration. With `rule` and `path`, also say why the rule runs on that file or not.",
            r#"{"type":"object","properties":{"id":{"type":"string","description":"the id of a finding"},"rule":{"type":"string","description":"a rule id such as tx0/go:self-assignment"},"path":{"type":"string","description":"a file relative to the root, with `rule`"},"verbose":{"type":"boolean","description":"with `id`, also the card of the rule"}},"additionalProperties":false}"#,
            None,
        ),
        tool(
            "suppress",
            "Suppress one finding with a comment in the syntax of its file, placed and checked so that it suppresses only that finding. Use it when a finding is wrong or intended; the reason is kept in the code.",
            r#"{"type":"object","properties":{"id":{"type":"string","description":"the id of the finding"},"reason":{"type":"string","minLength":1,"description":"why the finding is wrong or intended, on one line without double quotes"},"until":{"type":"string","pattern":"^[0-9]{4}-[0-9]{2}-[0-9]{2}$","description":"a date YYYY-MM-DD after which the suppression expires and the finding returns"}},"required":["id","reason"],"additionalProperties":false}"#,
            None,
        ),
        tool(
            "rules",
            "List installed rules, one line each: id, tier, level, summary. With `path`, only the rules that run on that file (`all: true` lists the others too, marked). Filter by `tier`, `level`, `pack` and words in `query`; at most `limit` rules per call (default 50), the next page with `offset`.",
            RULES_INPUT,
            Some(RULES_OUTPUT),
        ),
        tool(
            "status",
            "Say which tree and configuration the server uses, the counts of the last check with what it was made with (such as `--profile ci` from another process), the gate when that check used the project configuration, and where the session started.",
            r#"{"type":"object","properties":{},"additionalProperties":false}"#,
            None,
        ),
        tool(
            "metrics",
            "Measure the tree or some paths: lines of code, comment lines, complexity, nesting (complexity weighted by depth), length and parameters of functions, with totals, the `top` functions that rank highest, and duplicated code. `comment_density` and duplication `density` are percents of lines of code (3.27 means 3.27%); `units` in the result says so. Read-only.",
            crate::quality::METRICS_INPUT,
            None,
        ),
        tool(
            "coverage",
            "Line coverage from lcov, Cobertura or JaCoCo reports, mapped to the files of the tree: the total, the files with the most lines not run and, with `changed` or `since`, the coverage of the changed lines with the lines not run. Read-only.",
            crate::coverage::COVERAGE_INPUT,
            None,
        ),
        tool(
            "gate",
            "Evaluate the quality gate of tx0.toml: conditions on new code (with `changed` or `since`) and on the whole tree for findings by level, duplication, function complexity and coverage. Says which conditions fail and what makes them fail: functions over the complexity limit, new lines not covered, files with duplicated lines. Read-only.",
            crate::gate::GATE_INPUT,
            None,
        ),
    ];
    if server {
        tools.push(tool(
            "server_status",
            "What the team's tx0 server holds for this project: the last pushed analysis of the current branch (or `branch`), its findings by level and area, and its gate. Read-only.",
            r#"{"type":"object","properties":{"branch":{"type":"string","description":"a branch name; the current branch when missing"}}}"#,
            None,
        ));
    }
    Value::Array(tools)
}

const CHECK_CHANGED_INPUT: &str = r#"{"type":"object","properties":{
"since":{"type":"string","description":"a git revision such as main; by default the start of this session"},
"paths":{"type":"array","items":{"type":"string"},"description":"only changed files within these files or directories, relative to the root"},
"budget":{"type":"integer","minimum":100,"description":"tokens the text may take (default 1500); the rest is counted on one line"},
"block":{"type":"string","enum":["high","medium","low"],"description":"the least certainty that counts as blocking (default high)"}},"additionalProperties":false}"#;

const CHECK_CHANGED_OUTPUT: &str = r#"{"type":"object","properties":{
"summary":{"type":"object","properties":{"files":{"type":"integer"},"blocking":{"type":"integer"},"hints":{"type":"integer"},"existing":{"type":"integer"},"omitted":{"type":"integer"}},"required":["files","blocking","hints","existing","omitted"]},
"findings":{"type":"array","items":{"type":"object","properties":{"id":{"type":"string"},"rule":{"type":"string"},"level":{"type":"string","enum":["error","warning","note"]},"certainty":{"type":"string","enum":["high","medium","low"]},"blocking":{"type":"boolean"},"path":{"type":"string"},"line":{"type":"integer"},"column":{"type":"integer"},"end_line":{"type":"integer"},"end_column":{"type":"integer"},"source":{"type":["string","null"],"description":"the line the finding starts on, cut around the finding when long"},"message":{"type":"string"},"why":{"type":"string"},"fixable":{"type":"boolean"},"fix":{"type":["object","null"],"properties":{"applicability":{"type":"string","enum":["safe","unsafe","suggestion"]},"description":{"type":"string"},"diff":{"type":"string"},"diff_omitted":{"type":"string"}}}},"required":["id","rule","level","certainty","blocking","path","line","column","message","why","fixable","fix"]}}},"required":["summary","findings"]}"#;

const RULES_INPUT: &str = r#"{"type":"object","properties":{
"path":{"type":"string","description":"a file relative to the root: only the rules that run on it"},
"all":{"type":"boolean","description":"with path, also the rules that do not run on it, with runs: false"},
"tier":{"type":"string","enum":["default","recommended","strict","all"],"description":"only rules of this tier"},
"level":{"type":"string","enum":["error","warning","note"],"description":"only rules of this level (on path, as the configuration sets it)"},
"pack":{"type":"string","description":"only rules of this pack, such as security/injection, or of a theme, such as security"},
"query":{"type":"string","description":"words that the id or summary must contain, any case"},
"limit":{"type":"integer","minimum":1,"maximum":200,"description":"rules per call (default 50)"},
"offset":{"type":"integer","minimum":0,"description":"rules to skip, for the next page"}},"additionalProperties":false}"#;

const RULES_OUTPUT: &str = r#"{"type":"object","properties":{"total":{"type":"integer","description":"rules that match"},"offset":{"type":"integer"},"next_offset":{"type":["integer","null"],"description":"offset of the next page, null on the last"},"rules":{"type":"array","items":{"type":"object","properties":{"id":{"type":"string"},"pack":{"type":"string"},"tier":{"type":"string"},"level":{"type":"string"},"depth":{"type":"string"},"summary":{"type":"string"},"runs":{"type":"boolean"}},"required":["id","pack","tier","level","depth","summary"]}}},"required":["total","offset","next_offset","rules"]}"#;

const CHECK_INPUT: &str = r#"{"type":"object","properties":{
"paths":{"type":"array","items":{"type":"string"},"description":"files or directories to check, relative to the root; all when missing"},
"changed":{"type":"boolean","description":"only findings that are new in the changes not yet committed, compared with the last commit (check_changed compares with the start of the session)"},
"since":{"type":"string","description":"only findings that are new since this git revision, such as main"},
"new":{"type":"boolean","description":"only findings that are not in the baseline"},
"baseline":{"type":"string","description":"the baseline file, instead of the one in tx0.toml"},
"delta":{"type":"boolean","description":"compare with the previous check: mark new findings and list fixed ones"},
"level":{"type":"string","enum":["note","warning","error"],"description":"the lowest level to report"},
"max_findings":{"type":"integer","minimum":0,"description":"show at most this many findings (default 50, 0 for all)"}}}"#;

const REPORT_OUTPUT: &str = r#"{"type":"object","properties":{
"summary":{"type":"object","properties":{"findings":{"type":"integer"},"errors":{"type":"integer"},"warnings":{"type":"integer"},"notes":{"type":"integer"},"files":{"type":"integer"},"omitted":{"type":"integer"},"new":{"type":"integer"},"fixed":{"type":"integer"},"in_baseline":{"type":"integer"},"gate":{"type":"object","properties":{"passed":{"type":"boolean"},"failed":{"type":"array","items":{"type":"string"}}}}},"required":["findings","errors","warnings","notes","files","omitted"]},
"findings":{"type":"array","items":{"type":"object","properties":{"id":{"type":"string"},"rule":{"type":"string"},"severity":{"type":"string","enum":["error","warning","note"]},"path":{"type":"string"},"line":{"type":"integer"},"column":{"type":"integer"},"end_line":{"type":"integer"},"end_column":{"type":"integer"},"message":{"type":"string"},"notes":{"type":"array","items":{"type":"string"}},"labels":{"type":"array"},"fix":{"type":["object","null"]},"status":{"type":"string","enum":["new","open"]}},"required":["id","rule","severity","path","line","column","message"]}},
"fixed":{"type":"array","items":{"type":"object"}},
"syntax_errors":{"type":"object","description":"present when the content does not parse","properties":{"count":{"type":"integer"},"first_line":{"type":["integer","null"]},"note":{"type":"string"}}}},"required":["summary","findings"]}"#;

const FIX_OUTPUT: &str = r#"{"type":"object","properties":{"applied":{"type":"boolean","description":"whether files were written"},"reason":{"type":["string","null"],"description":"why nothing was written"},"needs_unsafe":{"type":"array","items":{"type":"string"},"description":"ids whose fix may change behaviour and needs unsafe: true"},"fixes":{"type":"integer"},"files":{"type":"array","items":{"type":"object","properties":{"path":{"type":"string"},"fixes":{"type":"integer"}}}},"ids":{"type":"array","items":{"type":"string"}},"skipped":{"type":"array","items":{"type":"object","properties":{"id":{"type":"string"},"reason":{"type":"string"}}}},"diff":{"type":"string"}},"required":["applied","reason","needs_unsafe","fixes","files","ids","skipped","diff"]}"#;

/// A session of the server that no server used for this long is not taken up again: the
/// next server starts a new one.
const RESUME_WITHIN: std::time::Duration = std::time::Duration::from_hours(12);

/// The file that names the session the servers of a tree use.
fn session_file(state: &State) -> PathBuf {
    state.last.with_file_name("mcp-session")
}

/// Sets the time of the session's record to now.
fn renew(file: &Path) {
    let _ = std::fs::File::options()
        .write(true)
        .open(file)
        .and_then(|f| f.set_modified(std::time::SystemTime::now()));
}

/// The session of a server, and whether it is taken up from a server before.
///
/// Clients give the server no session id, and they start a new server after a reconnect, a
/// crash or a restart while the agent's session goes on. So the session is kept per tree:
/// a server takes up the session of the last one when a server used it within
/// [`RESUME_WITHIN`] (each tool call counts) and it has its start recorded; otherwise it
/// starts a new one. Servers of the same tree that run at once share it.
fn server_session(state: &State) -> (Session, bool) {
    let file = session_file(state);
    let recent = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| std::time::SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < RESUME_WITHIN);
    if recent
        && let Ok(text) = std::fs::read_to_string(&file)
        && !text.trim().is_empty()
    {
        let session = Session::open(state, text.trim());
        if session.head().is_some() {
            renew(&file);
            return (session, true);
        }
    }
    let started =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let id = format!("mcp {} {started}", std::process::id());
    let _ = crate::atomic::replace(&file, format!("{id}\n").as_bytes(), false);
    (Session::open(state, &id), false)
}

/// Records the start of the session: the commit the tree is at and the content of the files
/// that are changed already, read now, before the server answers anything, so that an edit
/// right after the start is the agent's. Their findings are taken in a thread of its own.
fn start_snapshot(root: &Path, context: &Context, session: &Session) -> JoinHandle<()> {
    let mut contents: Vec<(String, Option<Vec<u8>>)> = Vec::new();
    if let Ok(head) = crate::changes::head(root) {
        session.set_head(&head);
        if let Ok(changed) =
            crate::changes::Pending::start(root, &head, true).and_then(crate::changes::Pending::finish)
        {
            let handled = changed.all().iter().filter(|p| crate::check::relevant(p));
            for path in handled.take(SNAPSHOT_LIMIT) {
                contents.push((path.clone(), std::fs::read(root.join(path)).ok()));
            }
        }
    }
    let (root, context, session) = (root.to_owned(), context.clone(), session.clone());
    std::thread::spawn(move || {
        if contents.is_empty() {
            return;
        }
        let checker = crate::check::checker();
        // The findings before the session, as check_changed will compare them.
        let choice = crate::check::Choice::default().for_agent();
        let Ok(tree) = Tree::open(&root, &checker, &context, &choice) else {
            return;
        };
        // Checked together, with the second phase, as the check after the edits will be.
        let mut read: Vec<(String, tx0_fingerprint::Fingerprint, String)> = Vec::new();
        for (path, bytes) in contents {
            match bytes {
                Some(bytes) => {
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    read.push((path, tx0_check::content_fingerprint(&bytes), text));
                }
                None => {
                    session.put(&path, FileBase::absent());
                }
            }
        }
        let texts: Vec<(&str, &str)> = read.iter().map(|(p, _, t)| (p.as_str(), t.as_str())).collect();
        for ((path, fingerprint, _), report) in read.iter().zip(tree.check_texts(&texts)) {
            session.put(path, FileBase::of(*fingerprint, Source::Before, report.as_ref()));
        }
        tree.sync();
    })
}
