//! The work behind `tx0 ui`, on a thread of its own so the interface never waits for it:
//! checking, watching the tree, applying fixes and writing suppressions.
//!
//! The engine keeps the index of the tree in memory and the findings in the order of
//! [`tx0_diagnostics::sort_findings`]. After a change on disk it refreshes only the paths
//! the system reported, checks only the files that changed, and sends the findings of those
//! files with their ids. The interface applies the same replacements to its
//! own copy, so a save in a large tree costs the work of one file. Writing the index and
//! the cache waits until the update is sent.
//!
//! A change of `tx0.toml` or of the baseline is read at once, and `r` reads both again
//! too. Where the system cannot watch the tree, the engine looks for changes every
//! [`POLL`] while the terminal has the focus, and says so.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// How long the engine waits for more changes before it writes its state.
const QUIET: Duration = Duration::from_millis(150);
/// How long a change of `tx0.toml` or the baseline may take to be written completely.
const SETTLE: Duration = Duration::from_millis(60);
/// How often the tree is looked at for changes where it cannot be watched.
pub(crate) const POLL: Duration = Duration::from_secs(2);
/// Files in the first batch of the first check, and in each one after it.
const FIRST_BATCH: usize = 256;
const BATCH: usize = 4096;
/// Changes of more files than this say in the status line that they are being checked.
const MANY: usize = 32;

use tx0_check::{Phase, Progress};
use tx0_config::Tier;
use tx0_diagnostics::suppress::Baseline;
use tx0_diagnostics::{Finding, finding_ids};
use tx0_index::{Index, Options, Scope};
use tx0_sys::watch::{Event, Watcher};

use crate::check::{BASELINE_FILE, CONFIG_FILE, Choice, Tree, checker, load_config};
use crate::{Context, Error, State, Target, fix, last, suppress, watch_below, within};

/// What the interface asks for.
#[derive(Debug)]
pub(crate) enum Request {
    /// Check the whole tree again.
    Rerun,
    /// Check with another tier.
    Tier(Tier),
    /// Apply the fix of a finding.
    Fix { id: String, path: String, unsafe_too: bool },
    /// Write a suppression comment for a finding.
    Suppress { id: String, path: String, reason: String },
    /// Paths changed on disk; `structural` when directories or ignore files did.
    Changed { paths: Vec<String>, structural: bool },
    /// Whether the tree is watched; when it cannot be, why, and the engine polls instead.
    Watching(Result<(), String>),
    /// Whether the terminal has the focus, which polling waits for.
    Focus(bool),
}

/// How the interface learns about changes on disk.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Watch {
    /// Not known yet.
    #[default]
    Starting,
    Watching,
    /// The system cannot watch the tree, for the reason given; the engine polls.
    Polling(String),
}

/// How long a check took and how much of it came from the cache.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Timing {
    pub(crate) millis: f64,
    pub(crate) files: usize,
    pub(crate) cached: usize,
}

/// The findings of one file after a change: path, findings, whether each is new, ids.
pub(crate) type Replaced = (String, Vec<Finding>, Vec<bool>, Vec<String>);

/// What the engine sends.
#[derive(Debug)]
pub(crate) enum Update {
    /// All findings, sorted, with their ids and whether each is new.
    All {
        findings: Vec<Finding>,
        ids: Vec<String>,
        fresh: Vec<bool>,
        timing: Timing,
        files: usize,
        /// The tier the findings were checked with, from `tx0.toml` unless chosen.
        tier: Tier,
    },
    /// More findings of the first check, after those sent before, while it goes on; ids
    /// among themselves. The `All` at its end replaces them.
    Part {
        findings: Vec<Finding>,
        ids: Vec<String>,
        fresh: Vec<bool>,
        /// Files checked so far, and in all.
        done: usize,
        of: usize,
    },
    /// The findings of some files replace theirs, with whether each is new and their ids.
    Files {
        replaced: Vec<Replaced>,
        timing: Timing,
    },
    /// The ids of all findings, when they differ from the ones sent before.
    Ids(Vec<String>),
    /// Work started that may take a while.
    Busy(&'static str),
    /// The work that [`Update::Busy`] announced found nothing to do.
    Idle,
    /// A message for the status bar.
    Note(String),
    /// How changes on disk are noticed.
    Watch(Watch),
    /// `tx0.toml` cannot be read, with the error, or it can again (`None`).
    Config(Option<String>),
    Failed(String),
}

/// Starts the engine and the watcher. Updates go to `deliver`, on the engine's thread.
pub(crate) fn spawn(
    target: Target,
    context: Context,
    choice: Choice,
    progress: Arc<Progress>,
    deliver: impl Fn(Update) + Send + 'static,
) -> Sender<Request> {
    let (requests, incoming) = channel();
    let watcher_requests = requests.clone();
    let root = target.root.clone();
    thread::spawn(move || watch(&root, &watcher_requests));
    thread::spawn(move || {
        if let Err(error) = serve(&target, &context, choice, progress, &incoming, &deliver) {
            deliver(Update::Failed(error.to_string()));
        }
    });
    requests
}

/// Watches the tree and turns batches of changes into requests. When the system cannot
/// watch it, or `TX0_UI_POLL` asks for polling, says why and ends; the engine then polls.
fn watch(root: &std::path::Path, requests: &Sender<Request>) {
    let options = crate::check::index_options();
    let mut scope = Scope::new(root, options);
    let started = if std::env::var_os("TX0_UI_POLL").is_some_and(|v| !v.is_empty() && v != "0") {
        Err("TX0_UI_POLL is set".to_owned())
    } else {
        Watcher::new(root).map_err(|e| e.to_string()).and_then(|mut watcher| {
            watch_below(&mut watcher, &mut scope, "").map_err(|e| e.to_string())?;
            Ok(watcher)
        })
    };
    let mut watcher = match started {
        Ok(watcher) => watcher,
        Err(why) => {
            let _ = requests.send(Request::Watching(Err(why)));
            return;
        }
    };
    if requests.send(Request::Watching(Ok(()))).is_err() {
        return;
    }
    while let Ok(events) = watcher.wait() {
        let structural = events.iter().any(|event| match event {
            Event::Rescan => true,
            Event::Changed { path, is_dir } => *is_dir || path.rsplit('/').next() == Some(".gitignore"),
        });
        if structural {
            scope = Scope::new(root, options);
            // A directory that cannot be watched would miss its changes; polling sees them.
            if let Err(why) = watch_below(&mut watcher, &mut scope, "") {
                let _ = requests.send(Request::Watching(Err(why.to_string())));
                return;
            }
        }
        let paths = events
            .into_iter()
            .filter_map(|event| match event {
                Event::Changed { path, .. } => Some(path),
                Event::Rescan => None,
            })
            .collect();
        if requests.send(Request::Changed { paths, structural }).is_err() {
            return;
        }
    }
}

struct Engine<'a> {
    tree: Tree<'a>,
    target: &'a Target,
    state: State,
    index: Index,
    scope: Scope,
    /// Findings in output order, whether each is new, and their ids.
    all: Vec<Finding>,
    fresh: Vec<bool>,
    ids: Vec<String>,
    /// The index changed since it was last written.
    unsaved: bool,
    /// Keys of the findings of the last recorded check, and the baseline if there is one.
    known: HashSet<String>,
    baseline: Option<Baseline>,
    /// The tier chosen in the interface, which a reread `tx0.toml` does not change.
    tier: Option<Tier>,
    /// What the command line chose besides `tx0.toml`, applied again when it is reread.
    choice: Choice,
    /// The error of the last reading of `tx0.toml`, if it failed.
    config_error: Option<String>,
    /// When `tx0.toml` and the baseline last changed, as they were last read.
    settings_stamp: (Option<SystemTime>, Option<SystemTime>),
    /// When the tree was last looked at, while it cannot be watched.
    polling: Option<Instant>,
    /// Whether the terminal has the focus; polling waits for it.
    focused: bool,
}

fn serve(
    target: &Target,
    context: &Context,
    choice: Choice,
    progress: Arc<Progress>,
    incoming: &Receiver<Request>,
    send: &dyn Fn(Update),
) -> Result<(), Error> {
    let checker = checker();
    let mut tree = Tree::open(&target.root, &checker, context, &choice)?;
    // The interface reads what the checks count, for its status line.
    tree.progress = Some(progress);
    let state = State::for_root(&target.root, context);
    let index = state.load();
    let scope = Scope::new(&target.root, Options::default());
    let mut engine = Engine {
        tree,
        target,
        state,
        index,
        scope,
        all: Vec::new(),
        fresh: Vec::new(),
        ids: Vec::new(),
        unsaved: false,
        known: HashSet::new(),
        baseline: None,
        tier: choice.tier,
        choice,
        config_error: None,
        settings_stamp: (None, None),
        polling: None,
        focused: true,
    };
    engine.read_records();
    send(Update::Busy("checking"));
    // The first check shows findings as files are done; later ones replace them at once.
    let all = engine.check_all_showing(Some(send))?;
    send(all);
    // Writing the index and computing all ids waits for a quiet moment, so a burst of
    // saves is answered at once. Without watching, the tree is looked at every `POLL`
    // while the terminal has the focus.
    let mut unsettled = false;
    loop {
        let poll_in = engine.polling.map(|at| POLL.saturating_sub(at.elapsed())).filter(|_| engine.focused);
        let wait = match (unsettled.then_some(QUIET), poll_in) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let request = match wait {
            Some(wait) => match incoming.recv_timeout(wait) {
                Ok(request) => request,
                Err(RecvTimeoutError::Timeout) => {
                    if unsettled {
                        engine.settle(send)?;
                        unsettled = false;
                    }
                    unsettled |= engine.poll(send)?;
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            },
            None => match incoming.recv() {
                Ok(request) => request,
                Err(_) => break,
            },
        };
        unsettled |= engine.answer(request, incoming, send)?;
    }
    Ok(())
}

impl Engine<'_> {
    /// Looks at the tree when it cannot be watched and the time has come; returns whether
    /// something was sent that needs settling.
    fn poll(&mut self, send: &dyn Fn(Update)) -> Result<bool, Error> {
        let Some(at) = self.polling else { return Ok(false) };
        if !self.focused || at.elapsed() < POLL {
            return Ok(false);
        }
        self.polling = Some(Instant::now());
        if self.settings_changed() {
            send(Update::Busy("checking"));
            self.reread(send);
            send(self.check_all()?);
            return Ok(false);
        }
        Ok(match self.check_changed(&[], true)? {
            Some(update) => {
                send(update);
                true
            }
            None => false,
        })
    }

    /// Answers a request of the interface or the watcher; returns whether something was
    /// sent that needs settling.
    fn answer(
        &mut self,
        request: Request,
        incoming: &Receiver<Request>,
        send: &dyn Fn(Update),
    ) -> Result<bool, Error> {
        match request {
            Request::Changed { mut paths, mut structural } => {
                // Take every change that is already waiting, so a burst is one check.
                while let Ok(Request::Changed { paths: more, structural: s }) = incoming.try_recv() {
                    paths.extend(more);
                    structural |= s;
                }
                if self.names_settings(&paths) {
                    // Other rules or another baseline: everything is checked again. A file
                    // being written can be seen empty, so the writing gets a moment to end,
                    // and the changes that came meanwhile are part of this check.
                    send(Update::Busy("checking"));
                    std::thread::sleep(SETTLE);
                    while let Ok(Request::Changed { .. }) = incoming.try_recv() {}
                    self.reread(send);
                    send(self.check_all()?);
                    return Ok(false);
                }
                if let Some(update) = self.check_changed_saying(&paths, structural, Some(send))? {
                    send(update);
                    return Ok(true);
                }
                send(Update::Idle);
            }
            Request::Rerun => {
                send(Update::Busy("checking"));
                self.reread(send);
                send(self.check_all()?);
            }
            Request::Tier(tier) => {
                send(Update::Busy("checking"));
                self.tier = Some(tier);
                self.tree.config.tier = tier;
                self.tree.config.tier_at = None;
                send(self.check_all()?);
                send(Update::Note(format!("Checked with tier {}.", tier.as_str())));
            }
            Request::Watching(Ok(())) => send(Update::Watch(Watch::Watching)),
            Request::Watching(Err(why)) => {
                self.polling = Some(Instant::now());
                send(Update::Watch(Watch::Polling(why)));
            }
            Request::Focus(now) => {
                // Coming back to the terminal looks at once.
                if now && !self.focused && self.polling.is_some() {
                    self.polling = Instant::now().checked_sub(POLL);
                    self.polling.get_or_insert_with(Instant::now);
                }
                self.focused = now;
            }
            Request::Fix { id, path, unsafe_too } => {
                let note = match self.fix(&id, &path, unsafe_too) {
                    Ok(note) => note,
                    Err(error) => format!("Not fixed: {error}"),
                };
                if let Some(update) = self.check_changed(&[path], false)? {
                    send(update);
                }
                send(Update::Note(note));
                return Ok(true);
            }
            Request::Suppress { id, path, reason } => {
                let paths = std::slice::from_ref(&path);
                let note = match suppress::suppress_in(&self.tree, paths, &id, &reason, None) {
                    Ok(done) => {
                        format!(
                            "Suppressed {} with a comment above line {} of {}.",
                            done.id, done.line, done.path
                        )
                    }
                    Err(error) => format!("Not suppressed: {error}"),
                };
                if let Some(update) = self.check_changed(&[path], false)? {
                    send(update);
                }
                send(Update::Note(note));
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// The baseline's path relative to the root.
    fn baseline_path(&self) -> String {
        self.tree.config.baseline.clone().unwrap_or_else(|| BASELINE_FILE.to_owned())
    }

    /// Whether `paths` name `tx0.toml` or the baseline.
    fn names_settings(&self, paths: &[String]) -> bool {
        let baseline = self.baseline_path();
        paths.iter().any(|p| p == CONFIG_FILE || *p == baseline)
    }

    /// When `tx0.toml` and the baseline last changed.
    fn stamp(&self) -> (Option<SystemTime>, Option<SystemTime>) {
        let root = &self.target.root;
        let stamp = |name: &str| std::fs::metadata(root.join(name)).and_then(|m| m.modified()).ok();
        (stamp(CONFIG_FILE), stamp(&self.baseline_path()))
    }

    /// Whether `tx0.toml` or the baseline changed since they were read, for polling.
    fn settings_changed(&self) -> bool {
        self.stamp() != self.settings_stamp
    }

    /// Reads the last recorded check and the baseline, which tell new findings.
    fn read_records(&mut self) {
        self.known =
            last::load(&self.state.last).unwrap_or_default().into_iter().map(|e| e.identity).collect();
        let file = self.target.root.join(self.baseline_path());
        self.baseline = std::fs::read_to_string(file).ok().and_then(|text| Baseline::decode(&text).ok());
        self.settings_stamp = self.stamp();
    }

    /// Reads `tx0.toml` and the baseline again. A configuration with an error is reported
    /// and the last good one stays in use.
    fn reread(&mut self, send: &dyn Fn(Update)) {
        match load_config(&self.target.root, self.tree.checker) {
            Ok(mut config) => {
                // The choice was checked when the interface started.
                let _ = self.choice.apply(&mut config);
                if let Some(tier) = self.tier {
                    config.tier = tier;
                    config.tier_at = None;
                }
                self.tree.config = config;
                if self.config_error.take().is_some() {
                    send(Update::Config(None));
                }
            }
            Err(error) => {
                // Paths in the error are shown relative to the root, as everywhere else.
                let root = format!("{}{}", self.target.root.display(), std::path::MAIN_SEPARATOR);
                let text = error.to_string().replace(&root, "");
                self.config_error = Some(text.clone());
                send(Update::Config(Some(text)));
            }
        }
        self.read_records();
    }

    fn is_fresh(&self, finding: &Finding) -> bool {
        if self.baseline.as_ref().is_some_and(|b| b.contains(finding)) {
            return false;
        }
        !self.known.is_empty() && !self.known.contains(&finding.identity.to_hex())
    }

    fn files(&self) -> Vec<tx0_index::Entry> {
        self.index.entries().iter().filter(|e| within(&self.target.scope, &e.path)).cloned().collect()
    }

    fn check_all(&mut self) -> Result<Update, Error> {
        self.check_all_showing(None)
    }

    /// Checks every file. With `send`, the files are checked in batches in the order of
    /// their paths, and the findings of each batch are sent as soon as it is done, so the
    /// first findings show long before a large tree is checked.
    fn check_all_showing(&mut self, send: Option<&dyn Fn(Update)>) -> Result<Update, Error> {
        let root = &self.target.root;
        let io = |e| Error::Io(root.clone(), e);
        let start = Instant::now();
        let progress = self.tree.progress.clone();
        if let Some(progress) = &progress {
            progress.reset();
            progress.set_phase(Phase::Scanning);
        }
        let counts = progress.as_deref().map(Progress::scan);
        let changes = self
            .index
            .refresh_counted(root, &self.state.probe, crate::check::index_options(), counts)
            .map_err(io)?;
        if !changes.is_empty() || changes.read > 0 {
            self.state.save(&self.index)?;
        }
        self.scope = Scope::new(root, Options::default());
        let files = self.files();
        if let Some(progress) = &progress {
            progress.plan(files.len());
        }
        let (mut all, mut checked, mut cached, mut done) = (Vec::new(), 0, 0, 0);
        while done < files.len() {
            // A small first batch to show something soon, then larger ones that keep every
            // thread busy.
            let size = match (send, done) {
                (None, _) => files.len(),
                (Some(_), 0) => FIRST_BATCH,
                (Some(_), _) => BATCH,
            };
            let batch = &files[done..(done + size).min(files.len())];
            done += batch.len();
            let report =
                self.tree.checker.check_with(&self.tree.request(batch), progress.as_deref()).map_err(io)?;
            let mut found = report.findings;
            found.extend(report.problems);
            tx0_diagnostics::sort_findings(&mut found);
            (checked, cached) = (checked + report.checked, cached + report.cached);
            if let Some(send) = send.filter(|_| done < files.len()) {
                let fresh = found.iter().map(|f| self.is_fresh(f)).collect();
                let ids = finding_ids(&found);
                send(Update::Part { findings: found.clone(), ids, fresh, done, of: files.len() });
            }
            // Batches follow the order of paths, so their sorted findings stay sorted.
            all.append(&mut found);
        }
        self.tree.sync();
        let timing = Timing { millis: millis(start), files: checked, cached };
        self.fresh = all.iter().map(|f| self.is_fresh(f)).collect();
        self.all = all;
        self.ids = finding_ids(&self.all);
        Ok(Update::All {
            findings: self.all.clone(),
            ids: self.ids.clone(),
            fresh: self.fresh.clone(),
            timing,
            files: checked,
            tier: self.tree.config.tier,
        })
    }

    /// Checks the files among `paths` that changed and returns their new findings, or
    /// `None` when nothing that is checked changed.
    fn check_changed(&mut self, paths: &[String], structural: bool) -> Result<Option<Update>, Error> {
        self.check_changed_saying(paths, structural, None)
    }

    /// [`Engine::check_changed`], saying through `send` that a check runs when it is of
    /// more than a few files, such as after switching branches.
    fn check_changed_saying(
        &mut self,
        paths: &[String],
        structural: bool,
        send: Option<&dyn Fn(Update)>,
    ) -> Result<Option<Update>, Error> {
        let progress = self.tree.progress.clone();
        if let Some(progress) = &progress {
            progress.reset();
        }
        if let Some(send) = send.filter(|_| structural || paths.len() > MANY) {
            if let Some(progress) = &progress {
                progress.set_phase(Phase::Scanning);
            }
            send(Update::Busy("checking changes"));
        }
        let root = self.target.root.clone();
        let io = |e| Error::Io(root.clone(), e);
        let start = Instant::now();
        let changes = if structural {
            self.scope = Scope::new(&root, Options::default());
            let counts = progress.as_deref().map(Progress::scan);
            self.index
                .refresh_counted(&root, &self.state.probe, crate::check::index_options(), counts)
                .map_err(io)?
        } else {
            self.index.refresh_paths(&mut self.scope, paths).map_err(io)?
        };
        // A fix or suppression just written may already be in the index; check its file
        // anyway, since the request names it.
        let mut touched: Vec<String> = changes.added.iter().chain(&changes.modified).cloned().collect();
        if !structural {
            touched.extend(paths.iter().filter(|p| self.index.get(p).is_some()).cloned());
        }
        touched.retain(|p| within(&self.target.scope, p));
        touched.sort();
        touched.dedup();
        let removed: Vec<String> =
            changes.removed.iter().filter(|p| within(&self.target.scope, p)).cloned().collect();
        if touched.is_empty() && removed.is_empty() {
            return Ok(None);
        }
        self.unsaved |= !changes.is_empty();
        let entries: Vec<tx0_index::Entry> =
            touched.iter().filter_map(|p| self.index.get(p).cloned()).collect();
        let report =
            self.tree.checker.check_with(&self.tree.request(&entries), progress.as_deref()).map_err(io)?;
        let mut found = report.findings;
        found.extend(report.problems);
        tx0_diagnostics::sort_findings(&mut found);
        let mut replaced = Vec::new();
        for path in touched.iter().chain(&removed) {
            let mine: Vec<Finding> = found.iter().filter(|f| &f.path == path).cloned().collect();
            let fresh: Vec<bool> = mine.iter().map(|f| self.is_fresh(f)).collect();
            // Ids of the file's findings among themselves; `settle` checks them against all.
            let ids = finding_ids(&mine);
            let start = self.all.partition_point(|f| f.path.as_str() < path.as_str());
            let end = start + self.all[start..].partition_point(|f| &f.path == path);
            self.all.splice(start..end, mine.iter().cloned());
            self.fresh.splice(start..end, fresh.iter().copied());
            self.ids.splice(start..end, ids.iter().cloned());
            replaced.push((path.clone(), mine, fresh, ids));
        }
        let timing = Timing { millis: millis(start), files: report.checked, cached: report.cached };
        Ok(Some(Update::Files { replaced, timing }))
    }

    /// The work after an update was sent: writing the index and the cache, and computing
    /// the ids of all findings, which differ from the ids sent only when prefixes of
    /// different files collide.
    fn settle(&mut self, send: &dyn Fn(Update)) -> Result<(), Error> {
        if self.unsaved {
            self.state.save(&self.index)?;
            self.unsaved = false;
        }
        self.tree.sync();
        let ids = finding_ids(&self.all);
        if ids != self.ids {
            self.ids.clone_from(&ids);
            send(Update::Ids(ids));
        }
        Ok(())
    }

    fn fix(&self, id: &str, path: &str, unsafe_too: bool) -> Result<String, Error> {
        let target = Target { root: self.target.root.clone(), scope: vec![path.to_owned()] };
        let options =
            fix::Options { unsafe_too, dry_run: false, diff: false, ids: vec![id], named_safe_only: false };
        let fixed = fix::compute(&self.tree, &target, &options)?;
        if let Some((_, reason)) = fixed.skipped.first() {
            return Err(Error::Invalid(reason.clone()));
        }
        fix::write(&self.tree, &fixed)?;
        Ok(format!("Fixed {id} in {path}."))
    }
}

fn millis(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}
