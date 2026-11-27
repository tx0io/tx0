//! The work behind `tx0 ui`, on a thread of its own so the interface never waits for it:
//! checking, watching the tree, applying fixes and writing suppressions.
//!
//! The engine keeps the index of the tree in memory and the findings in the order of
//! [`tx0_diagnostics::sort_findings`]. After a change on disk it refreshes only the paths
//! the system reported, checks only the files that changed, and sends the findings of those
//! files with their ids. The interface applies the same replacements to its
//! own copy, so a save in a large tree costs the work of one file. Writing the index and
//! the cache waits until the update is sent.

use std::collections::HashSet;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

/// How long the engine waits for more changes before it writes its state.
const QUIET: Duration = Duration::from_millis(150);

use tx0_config::Tier;
use tx0_diagnostics::suppress::Baseline;
use tx0_diagnostics::{Finding, finding_ids};
use tx0_index::{Index, Options, Scope};
use tx0_sys::term::Waker;
use tx0_sys::watch::{Event, Watcher};

use crate::check::{BASELINE_FILE, Tree, checker};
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
    /// A message for the status bar.
    Note(String),
    Failed(String),
}

/// Starts the engine and the watcher. Every update is followed by a wake-up of `waker`.
pub(crate) fn spawn(
    target: Target,
    context: Context,
    tier: Option<Tier>,
    waker: Waker,
) -> (Sender<Request>, Receiver<Update>) {
    let (requests, incoming) = channel();
    let (outgoing, updates) = channel();
    let watcher_requests = requests.clone();
    let root = target.root.clone();
    let watcher_waker = waker.clone();
    thread::spawn(move || watch(&root, &watcher_requests, &watcher_waker));
    thread::spawn(move || {
        let send = |update: Update| {
            let _ = outgoing.send(update);
            waker.wake();
        };
        if let Err(error) = serve(&target, &context, tier, &incoming, &send) {
            send(Update::Failed(error.to_string()));
        }
    });
    (requests, updates)
}

/// Watches the tree and turns batches of changes into requests. Ends quietly when the
/// system has no watching; the interface then updates on `r` only.
fn watch(root: &std::path::Path, requests: &Sender<Request>, waker: &Waker) {
    let options = Options::default();
    let mut scope = Scope::new(root, options);
    let Ok(mut watcher) = Watcher::new(root) else { return };
    if watch_below(&mut watcher, &mut scope, "").is_err() {
        return;
    }
    while let Ok(events) = watcher.wait() {
        let structural = events.iter().any(|event| match event {
            Event::Rescan => true,
            Event::Changed { path, is_dir } => *is_dir || path.rsplit('/').next() == Some(".gitignore"),
        });
        if structural {
            scope = Scope::new(root, options);
            let _ = watch_below(&mut watcher, &mut scope, "");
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
        waker.wake();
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
}

fn serve(
    target: &Target,
    context: &Context,
    tier: Option<Tier>,
    incoming: &Receiver<Request>,
    send: &dyn Fn(Update),
) -> Result<(), Error> {
    let checker = checker();
    let tree = Tree::open(&target.root, &checker, context, tier)?;
    let state = State::for_root(&target.root, context)?;
    let known: HashSet<String> =
        last::load(&state.last).unwrap_or_default().into_iter().map(|entry| entry.identity).collect();
    let baseline_file = target.root.join(tree.config.baseline.as_deref().unwrap_or(BASELINE_FILE));
    let baseline = std::fs::read_to_string(baseline_file).ok().and_then(|text| Baseline::decode(&text).ok());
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
        known,
        baseline,
    };
    send(Update::Busy("checking"));
    send(engine.check_all()?);
    // Writing the index and computing all ids waits for a quiet moment, so a burst of
    // saves is answered at once.
    let mut unsettled = false;
    loop {
        let request = if unsettled {
            match incoming.recv_timeout(QUIET) {
                Ok(request) => request,
                Err(RecvTimeoutError::Timeout) => {
                    engine.settle(send)?;
                    unsettled = false;
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match incoming.recv() {
                Ok(request) => request,
                Err(_) => break,
            }
        };
        match request {
            Request::Changed { mut paths, mut structural } => {
                // Take every change that is already waiting, so a burst is one check.
                while let Ok(Request::Changed { paths: more, structural: s }) = incoming.try_recv() {
                    paths.extend(more);
                    structural |= s;
                }
                if let Some(update) = engine.check_changed(&paths, structural)? {
                    send(update);
                    unsettled = true;
                }
            }
            Request::Rerun => {
                send(Update::Busy("checking"));
                send(engine.check_all()?);
            }
            Request::Tier(tier) => {
                send(Update::Busy("checking"));
                engine.tree.config.tier = tier;
                engine.tree.config.tier_at = None;
                send(engine.check_all()?);
                send(Update::Note(format!("tier {}", tier.as_str())));
            }
            Request::Fix { id, path, unsafe_too } => {
                let note = match engine.fix(&id, &path, unsafe_too) {
                    Ok(note) => note,
                    Err(error) => format!("not fixed: {error}"),
                };
                if let Some(update) = engine.check_changed(&[path], false)? {
                    send(update);
                }
                send(Update::Note(note));
                unsettled = true;
            }
            Request::Suppress { id, path, reason } => {
                let note = match suppress::suppress_in(
                    &engine.tree,
                    std::slice::from_ref(&path),
                    &id,
                    &reason,
                    None,
                ) {
                    Ok(done) => format!("suppressed {} at {}:{}", done.id, done.path, done.line),
                    Err(error) => format!("not suppressed: {error}"),
                };
                if let Some(update) = engine.check_changed(&[path], false)? {
                    send(update);
                }
                send(Update::Note(note));
                unsettled = true;
            }
        }
    }
    Ok(())
}

impl Engine<'_> {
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
        let root = &self.target.root;
        let io = |e| Error::Io(root.clone(), e);
        let start = Instant::now();
        let changes = self.index.refresh_with(root, &self.state.probe, Options::default()).map_err(io)?;
        if !changes.is_empty() || changes.read > 0 {
            self.state.save(&self.index)?;
        }
        self.scope = Scope::new(root, Options::default());
        let files = self.files();
        let report = self.tree.checker.check(&self.tree.request(&files)).map_err(io)?;
        self.tree.sync();
        let mut all = report.findings;
        all.extend(report.problems);
        tx0_diagnostics::sort_findings(&mut all);
        let timing = Timing { millis: millis(start), files: report.checked, cached: report.cached };
        self.fresh = all.iter().map(|f| self.is_fresh(f)).collect();
        self.all = all;
        self.ids = finding_ids(&self.all);
        Ok(Update::All {
            findings: self.all.clone(),
            ids: self.ids.clone(),
            fresh: self.fresh.clone(),
            timing,
            files: files.len(),
        })
    }

    /// Checks the files among `paths` that changed and returns their new findings, or
    /// `None` when nothing that is checked changed.
    fn check_changed(&mut self, paths: &[String], structural: bool) -> Result<Option<Update>, Error> {
        let root = self.target.root.clone();
        let io = |e| Error::Io(root.clone(), e);
        let start = Instant::now();
        let changes = if structural {
            self.scope = Scope::new(&root, Options::default());
            self.index.refresh_with(&root, &self.state.probe, Options::default()).map_err(io)?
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
        let report = self.tree.checker.check(&self.tree.request(&entries)).map_err(io)?;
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
        let options = fix::Options { unsafe_too, dry_run: false, diff: false, ids: vec![id] };
        let fixed = fix::compute(&self.tree, &target, &options)?;
        if let Some((_, reason)) = fixed.skipped.first() {
            return Err(Error::Invalid(reason.clone()));
        }
        fix::write(&self.tree, &fixed)?;
        Ok(format!("fixed {id} in {path}"))
    }
}

fn millis(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}
