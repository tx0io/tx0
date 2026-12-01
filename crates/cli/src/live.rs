//! `tx0 watch` in a terminal: the findings of the tree, kept current as files change, with
//! keys to act on them.
//!
//! Three threads share the work. The watcher blocks on change notifications, the engine
//! blocks on requests and does the checking, and the main thread blocks on the terminal:
//! keys, resizes, and the wake-ups that say an update is ready. Nothing runs while nothing
//! happens, so an idle watch uses no CPU. Only while a check runs does the main thread
//! wake on a timer, to turn the spinner.
//!
//! By default the view is a log: each change adds a line with the files and the time, and
//! the findings that came (`+`) and went (`-`), above a status line with the keys. With
//! `--live` it takes the whole screen and shows all current findings.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use tx0_check::{Phase, Progress};
use tx0_diagnostics::{Finding, LineIndex, Look, Paint, Severity, id_hash, ids_of_hashes, paint, symbol};
use tx0_index::{Index, Scope};
use tx0_sys::term::{Terminal, Waker};

use crate::check::{Tree, checker, index_scope};
use crate::console::{Console, count, duration, plural};
use crate::watched::{Gathered, Watched, changed_paths};
use crate::{Context, Error, State, Target, fix};

/// How long the engine waits for more changes before it writes the index and the cache.
const QUIET: Duration = Duration::from_millis(150);

/// Time between two turns of the spinner while a check runs.
const TICK: Duration = Duration::from_millis(80);

const SPINNER: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

/// Findings listed when the watch starts in the log view; more are counted only.
const LISTED_AT_START: usize = 12;

/// Findings that came or went in one change that are listed; more are counted only.
const LISTED_PER_CHANGE: usize = 20;

pub(crate) const KEYS: &str = "q quit  r recheck  c clear  f fix  o open  u ui";

/// A finding with its id and its place, as the views show it.
#[derive(Clone, Debug)]
struct Item {
    /// Shared with the items of earlier checks while the file is unchanged.
    finding: Arc<Finding>,
    id: String,
    line: u32,
    column: u32,
}

/// What the engine is asked to do.
enum Request {
    /// Files changed: what changed is in the [`Gathered`] the watcher and the engine share.
    Changed,
    Recheck,
    Fix,
    /// Write what is unsaved and say so, before the process ends.
    Quit,
}

/// What the engine reports.
enum Update {
    /// Files changed, as the watcher says: the check of them starts.
    Changed(String),
    /// A check of this many files started.
    Checking(usize),
    /// The files that changed were not changed after all, or are not checked.
    Unchanged,
    Checked(Checked),
    /// The message of a fix run.
    Fixed(String),
    Failed(String),
    /// The index and the cache are written; the process may end.
    Saved,
}

struct Checked {
    /// All current findings, in output order.
    items: Arc<Vec<Item>>,
    /// The paths whose change led to this check; empty for a check of the whole tree.
    paths: Vec<String>,
    came: Vec<Item>,
    went: Vec<Item>,
    elapsed: Duration,
    files: usize,
    /// Files in the index.
    indexed: usize,
    first: bool,
}

/// Runs the watch until `q`. Fails before taking the terminal if the tree cannot be read.
pub(crate) fn run(path: &Path, live: bool, context: &Context) -> Result<(), Error> {
    let root = crate::canonical(path)?;
    let target = Target { root: root.clone(), scope: Vec::new() };
    let mut terminal = Terminal::open().map_err(|e| Error::Io(PathBuf::from("<terminal>"), e))?;
    let waker = terminal.waker();
    let (requests, incoming) = channel();
    let (outgoing, updates) = channel();
    // The engine counts here and the view reads it, for the status line.
    let progress = Arc::new(Progress::default());
    let gathered = Arc::new(Gathered::default());
    {
        let (root, requests, waker) = (root.clone(), requests.clone(), waker.clone());
        let (outgoing, gathered) = (outgoing.clone(), Arc::clone(&gathered));
        std::thread::spawn(move || watch_tree(&root, &gathered, &requests, &outgoing, &waker));
    }
    {
        let (context, waker, progress) = (context.clone(), waker.clone(), Arc::clone(&progress));
        std::thread::spawn(move || {
            let send = |update| {
                let _ = outgoing.send(update);
                waker.wake();
            };
            if let Err(error) = serve(&target, &context, &progress, &gathered, &incoming, &send) {
                send(Update::Failed(error.to_string()));
            }
        });
    }
    let console = &context.console;
    let mut view = View::new(root, console, live, progress);
    terminal.enable_raw().map_err(|e| Error::Io(PathBuf::from("<terminal>"), e))?;
    let screen = Screen::enter(live);
    let result = view.run(&mut terminal, &requests, &updates);
    drop(screen);
    let _ = terminal.restore();
    // What the engine has not written yet is written before the process ends.
    if requests.send(Request::Quit).is_ok() {
        let deadline = Instant::now() + Duration::from_secs(10);
        while let Ok(update) = updates.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            if matches!(update, Update::Saved | Update::Failed(_)) {
                break;
            }
        }
    }
    match result? {
        After::Quit => Ok(()),
        After::Ui => switch_to_ui(&view.root),
    }
}

/// The alternate screen of `--live`, left when dropped, also on errors and panics that
/// unwind.
struct Screen {
    live: bool,
}

impl Screen {
    fn enter(live: bool) -> Self {
        if live {
            write_out("\x1b[?1049h\x1b[?25l\x1b[H\x1b[2J");
        }
        Self { live }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        if self.live {
            write_out("\x1b[?25h\x1b[?1049l");
        } else {
            write_out("\r\x1b[2K");
        }
    }
}

/// Writes to standard output at once, outside any buffer.
fn write_out(text: &str) {
    use std::io::Write as _;
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
}

/// Hands the terminal to `tx0 ui` on the same root. On Unix the process becomes the
/// interface; elsewhere the interface runs as a child and the watch ends with it.
fn switch_to_ui(root: &Path) -> Result<(), Error> {
    let exe = std::env::current_exe().map_err(|e| Error::Io(PathBuf::from("tx0"), e))?;
    let mut command = std::process::Command::new(exe);
    command.arg("ui").arg("--root").arg(root).arg(root);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let error = command.exec();
        Err(Error::Io(PathBuf::from("tx0 ui"), error))
    }
    #[cfg(not(unix))]
    {
        command.status().map(drop).map_err(|e| Error::Io(PathBuf::from("tx0 ui"), e))
    }
}

/// Turns change notifications into requests: gathers what changed and tells the engine when
/// nothing waited before.
fn watch_tree(
    root: &Path,
    gathered: &Gathered,
    requests: &Sender<Request>,
    updates: &Sender<Update>,
    waker: &Waker,
) {
    let mut watched = match Watched::start(root) {
        Ok(watched) => watched,
        Err(error) => {
            let _ = updates.send(Update::Failed(format!("{} cannot be watched: {error}", root.display())));
            waker.wake();
            return;
        }
    };
    while let Ok(events) = watched.watcher.wait() {
        let (paths, structural) = changed_paths(events);
        if structural {
            // The engine refreshes everything anyway; a directory that cannot be watched now
            // is watched again at the next structural change.
            let _ = watched.rewatch();
        }
        if gathered.add(paths, structural) && requests.send(Request::Changed).is_err() {
            return;
        }
    }
}

/// The engine: checks the whole tree once, then the files that change, and answers keys.
fn serve(
    target: &Target,
    context: &Context,
    progress: &Arc<Progress>,
    gathered: &Gathered,
    incoming: &Receiver<Request>,
    send: &dyn Fn(Update),
) -> Result<(), Error> {
    let checker = checker();
    let mut tree = Tree::open(&target.root, &checker, context, &crate::check::Choice::default())?;
    tree.progress = Some(Arc::clone(progress));
    let state = State::for_root(&target.root, context);
    let mut engine = Engine {
        tree,
        target,
        index: state.load(),
        state,
        scope: index_scope(&target.root),
        items: Arc::new(Vec::new()),
        unsaved: false,
    };
    engine.full(send, true)?;
    loop {
        let request = if engine.unsaved {
            match incoming.recv_timeout(QUIET) {
                Ok(request) => request,
                Err(RecvTimeoutError::Timeout) => {
                    engine.settle()?;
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
            Request::Changed => {
                // Changes that came while the last check ran are one check.
                let mut recheck = false;
                while let Ok(more) = incoming.try_recv() {
                    match more {
                        Request::Changed => {}
                        Request::Recheck => recheck = true,
                        Request::Fix => engine.fix(send),
                        Request::Quit => return engine.quit(send),
                    }
                }
                let batch = gathered.take();
                if batch.paths.is_empty() && !batch.structural && !recheck {
                    // Taken by the check before.
                    continue;
                }
                send(Update::Changed(describe(&batch.paths)));
                engine.changed(&batch.paths, batch.structural || recheck, send)?;
            }
            Request::Recheck => engine.full(send, false)?,
            Request::Fix => engine.fix(send),
            Request::Quit => return engine.quit(send),
        }
    }
    engine.settle()
}

struct Engine<'a> {
    tree: Tree<'a>,
    target: &'a Target,
    state: State,
    index: Index,
    scope: Scope,
    items: Arc<Vec<Item>>,
    unsaved: bool,
}

impl Engine<'_> {
    fn io(&self) -> impl Fn(std::io::Error) -> Error + '_ {
        |e| Error::Io(self.target.root.clone(), e)
    }

    /// Refreshes the index and checks every file.
    fn full(&mut self, send: &dyn Fn(Update), first: bool) -> Result<(), Error> {
        let start = Instant::now();
        let root = self.target.root.clone();
        let progress = self.tree.progress.clone();
        if let Some(progress) = &progress {
            progress.reset();
            progress.set_phase(Phase::Scanning);
        }
        self.scope = index_scope(&root);
        let counts = progress.as_deref().map(Progress::scan);
        let changes = self
            .index
            .refresh_counted(&root, &self.state.probe, crate::check::index_options(), counts)
            .map_err(self.io())?;
        self.unsaved |= !changes.is_empty() || changes.read > 0;
        let entries = self.index.entries().to_vec();
        send(Update::Checking(entries.len()));
        let report = self
            .tree
            .checker
            .check_with(&self.tree.request(&entries, false), progress.as_deref())
            .map_err(self.io())?;
        let mut found = report.findings;
        found.extend(report.problems);
        self.replace(found, None, Vec::new(), (start, report.checked), send, first);
        self.unsaved = true;
        Ok(())
    }

    /// Checks the files among `paths` that changed.
    fn changed(&mut self, paths: &[String], structural: bool, send: &dyn Fn(Update)) -> Result<(), Error> {
        if structural {
            return self.full(send, false);
        }
        let start = Instant::now();
        let changes = self.index.refresh_paths(&mut self.scope, paths).map_err(self.io())?;
        if changes.is_empty() {
            send(Update::Unchanged);
            return Ok(());
        }
        self.unsaved = true;
        let mut touched: Vec<String> = changes.added.iter().chain(&changes.modified).cloned().collect();
        touched.sort();
        let entries: Vec<tx0_index::Entry> =
            touched.iter().filter_map(|p| self.index.get(p).cloned()).collect();
        send(Update::Checking(entries.len()));
        let progress = self.tree.progress.as_deref();
        if let Some(progress) = progress {
            progress.reset();
        }
        let report =
            self.tree.checker.check_with(&self.tree.request(&entries, true), progress).map_err(self.io())?;
        let mut found = report.findings;
        found.extend(report.problems);
        let mut all = touched;
        all.extend(changes.removed.iter().cloned());
        all.sort();
        self.replace(found, Some(&all), all.clone(), (start, report.checked), send, false);
        Ok(())
    }

    /// Makes `found` the findings of the files in `within` (of all files for `None`), and
    /// reports what came and went.
    fn replace(
        &mut self,
        found: Vec<Finding>,
        within: Option<&[String]>,
        paths: Vec<String>,
        (start, files): (Instant, usize),
        send: &dyn Fn(Update),
        first: bool,
    ) {
        let inside = |path: &str| within.is_none_or(|w| w.binary_search_by(|p| p.as_str().cmp(path)).is_ok());
        let root = &self.target.root;
        // Places of the new findings, each file read once, as far as its last finding.
        let mut fresh: Vec<(Arc<Finding>, u32, u32)> = Vec::with_capacity(found.len());
        let mut file: Option<(String, String, LineIndex)> = None;
        let mut found = found;
        tx0_diagnostics::sort_findings(&mut found);
        // The last offset of a finding in the file of each finding, from the end.
        let mut last = vec![0u32; found.len()];
        for at in (0..found.len()).rev() {
            let same_file = found.get(at + 1).is_some_and(|next| next.path == found[at].path);
            last[at] = if same_file { last[at + 1].max(found[at].span.start) } else { found[at].span.start };
        }
        for (finding, last) in found.into_iter().zip(last) {
            if file.as_ref().is_none_or(|(path, ..)| *path != finding.path) {
                let text = read_prefix(&root.join(&finding.path), last as usize);
                let index = LineIndex::new(&text);
                file = Some((finding.path.clone(), text, index));
            }
            let (_, text, index) = file.as_ref().expect("read above");
            let at = index.position(text, finding.span.start);
            fresh.push((Arc::new(finding), at.line + 1, at.column_utf8 + 1));
        }
        // The findings of the other files stay as they are. Both lists are in the order of
        // `sort_findings`, so one merge keeps it; of equal ones the new come first.
        let mut kept = self
            .items
            .iter()
            .filter(|i| !inside(&i.finding.path))
            .map(|i| (Arc::clone(&i.finding), i.line, i.column))
            .peekable();
        let mut fresh = fresh.into_iter().peekable();
        let mut placed = Vec::with_capacity(fresh.len() + self.items.len());
        loop {
            let take_fresh = match (fresh.peek(), kept.peek()) {
                (Some(a), Some(b)) => sort_key(&a.0) <= sort_key(&b.0),
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (None, None) => break,
            };
            placed.extend(if take_fresh { fresh.next() } else { kept.next() });
        }
        let hashes: Vec<_> = placed.iter().map(|p| id_hash(p.0.identity)).collect();
        let found_in: Vec<&str> = placed.iter().map(|p| p.0.path.as_str()).collect();
        let ids = ids_of_hashes(&hashes, &found_in);
        let items: Vec<Item> = placed
            .into_iter()
            .zip(ids)
            .map(|((finding, line, column), id)| Item { finding, id, line, column })
            .collect();
        let before: HashSet<_> =
            self.items.iter().filter(|i| inside(&i.finding.path)).map(place_key).collect();
        let after: HashSet<_> = items.iter().filter(|i| inside(&i.finding.path)).map(place_key).collect();
        let came = if first {
            Vec::new()
        } else {
            items
                .iter()
                .filter(|i| inside(&i.finding.path) && !before.contains(&place_key(i)))
                .cloned()
                .collect()
        };
        let went = self
            .items
            .iter()
            .filter(|i| inside(&i.finding.path) && !after.contains(&place_key(i)))
            .cloned()
            .collect();
        self.items = Arc::new(items);
        send(Update::Checked(Checked {
            items: Arc::clone(&self.items),
            paths,
            came,
            went,
            elapsed: start.elapsed(),
            files,
            indexed: self.index.entries().len(),
            first,
        }));
    }

    /// Applies every safe fix. The files it writes come back as changes.
    fn fix(&self, send: &dyn Fn(Update)) {
        let options = fix::Options::default();
        let message = fix::compute(&self.tree, self.target, &options)
            .and_then(|fixed| fix::write(&self.tree, &fixed).map(|()| fixed))
            .map_or_else(
                |error| format!("no fixes applied: {error}"),
                |fixed| match fixed.total() {
                    0 => "no safe fixes to apply".to_owned(),
                    n => format!(
                        "applied {} in {}",
                        plural(n, "fix", "fixes"),
                        plural(fixed.counts.len(), "file", "files")
                    ),
                },
            );
        send(Update::Fixed(message));
    }

    fn quit(&mut self, send: &dyn Fn(Update)) -> Result<(), Error> {
        let result = self.settle();
        send(Update::Saved);
        result
    }

    /// Writes the index and the cache once changes pause.
    fn settle(&mut self) -> Result<(), Error> {
        if self.unsaved {
            self.state.save(&self.index)?;
            self.tree.sync();
            self.unsaved = false;
        }
        Ok(())
    }
}

/// What the main thread does after the view ends.
enum After {
    Quit,
    Ui,
}

/// The state of the view on the main thread.
struct View {
    root: PathBuf,
    color: bool,
    width: usize,
    live: bool,
    items: Arc<Vec<Item>>,
    /// Ids of the findings that came since the watch started or was cleared, for `--live`.
    came: HashSet<String>,
    /// What the status line says.
    status: Status,
    indexed: usize,
    tick: usize,
    /// The last change, for the footer of `--live`.
    last: String,
    /// The last finding that came, which `o` opens.
    latest: Option<Item>,
    /// What the engine counts while it checks.
    progress: Arc<Progress>,
    /// How long the last check took.
    took: Duration,
}

enum Status {
    Starting(Instant),
    /// Files changed, named; the check of them has not started yet.
    Changed(String, Instant),
    /// A check of this many files runs, with what changed if a change started it.
    Checking(usize, Instant, Option<String>),
    Done(Duration),
    Failed(String),
}

impl View {
    fn new(root: PathBuf, console: &Console, live: bool, progress: Arc<Progress>) -> Self {
        Self {
            root,
            color: console.color(),
            width: console.width(),
            live,
            items: Arc::new(Vec::new()),
            came: HashSet::new(),
            status: Status::Starting(Instant::now()),
            indexed: 0,
            tick: 0,
            last: String::new(),
            latest: None,
            progress,
            took: Duration::ZERO,
        }
    }

    fn look(&self) -> Look<'static> {
        Look { color: self.color, width: self.width, links: None }
    }

    fn busy(&self) -> bool {
        matches!(self.status, Status::Starting(_) | Status::Changed(..) | Status::Checking(..))
    }

    fn run(
        &mut self,
        terminal: &mut Terminal,
        requests: &Sender<Request>,
        updates: &Receiver<Update>,
    ) -> Result<After, Error> {
        let term_error = |e| Error::Io(PathBuf::from("<terminal>"), e);
        if let Ok(size) = terminal.size() {
            self.width = usize::from(size.cols).max(20);
        }
        let mut rows = terminal.size().map_or(24, |s| usize::from(s.rows));
        self.draw(terminal, "", rows);
        loop {
            let wake = terminal.wait(self.busy().then_some(TICK)).map_err(term_error)?;
            let mut log = String::new();
            if let (true, Ok(size)) = (wake.resized, terminal.size()) {
                self.width = usize::from(size.cols).max(20);
                rows = usize::from(size.rows);
            }
            if wake.input {
                let mut buffer = [0u8; 64];
                // At the end of the input, or when the terminal went away, the view goes on
                // without keys, as a log under a service manager does: it ends on a signal.
                let n = terminal.read(&mut buffer).unwrap_or(0);
                if n == 0 {
                    terminal.close_input();
                }
                for &key in &buffer[..n] {
                    match key {
                        b'q' | 3 | 4 => return Ok(After::Quit),
                        b'u' => return Ok(After::Ui),
                        b'r' => {
                            let _ = requests.send(Request::Recheck);
                        }
                        b'f' => {
                            let _ = requests.send(Request::Fix);
                            let _ = writeln!(log, "{}", self.dim("applying safe fixes"));
                        }
                        b'c' => {
                            self.came.clear();
                            self.last.clear();
                            if !self.live {
                                write_out("\x1b[H\x1b[2J");
                            }
                        }
                        b'o' => {
                            if let Some(message) = self.open(terminal) {
                                let _ = writeln!(log, "{message}");
                            }
                        }
                        _ => {}
                    }
                }
            }
            while let Ok(update) = updates.try_recv() {
                self.apply(update, &mut log);
            }
            self.tick += 1;
            self.draw(terminal, &log, rows);
        }
    }

    fn apply(&mut self, update: Update, log: &mut String) {
        match update {
            Update::Changed(what) => self.status = Status::Changed(what, Instant::now()),
            Update::Unchanged => {
                if matches!(self.status, Status::Changed(..)) {
                    self.status = Status::Done(self.took);
                }
            }
            Update::Checking(files) => {
                let (since, what) = match std::mem::replace(&mut self.status, Status::Done(Duration::ZERO)) {
                    Status::Changed(what, since) => (since, Some(what)),
                    Status::Starting(since) => (since, None),
                    _ => (Instant::now(), None),
                };
                self.status = Status::Checking(files, since, what);
            }
            Update::Fixed(message) => {
                let _ = writeln!(log, "{}", self.dim(&message));
            }
            Update::Failed(message) => {
                let _ = writeln!(log, "{message}");
                self.status = Status::Failed(message);
            }
            Update::Saved => {}
            Update::Checked(checked) => {
                self.status = Status::Done(checked.elapsed);
                self.took = checked.elapsed;
                self.indexed = checked.indexed;
                self.items = Arc::clone(&checked.items);
                for item in &checked.came {
                    self.came.insert(item.id.clone());
                }
                // Only current findings are marked, so the ids of those that went are let go
                // and the set stays as large as the findings at most.
                if self.came.len() > self.items.len() {
                    let current: HashSet<&str> = self.items.iter().map(|i| i.id.as_str()).collect();
                    self.came.retain(|id| current.contains(id.as_str()));
                }
                if let Some(item) = checked.came.last() {
                    self.latest = Some(item.clone());
                }
                if checked.first {
                    self.first_lines(log, checked.files, checked.elapsed);
                } else {
                    self.change_lines(log, &checked);
                }
            }
        }
    }

    fn dim(&self, text: &str) -> String {
        let mut out = String::new();
        let _ = paint(&mut out, &self.look(), Paint::Dim, text);
        out
    }

    /// The counts of the current findings by level, such as `✖ 2 errors  ▲ 5 warnings`.
    fn counts(&self) -> String {
        let look = self.look();
        let mut out = String::new();
        let mut by = [0usize; 3];
        for item in self.items.iter() {
            by[item.finding.severity as usize] += 1;
        }
        if self.items.is_empty() {
            let _ = paint(&mut out, &look, Paint::BoldGreen, "✔ no findings");
            return out;
        }
        for (severity, n, one, many) in [
            (Severity::Error, by[0], "error", "errors"),
            (Severity::Warning, by[1], "warning", "warnings"),
            (Severity::Note, by[2], "note", "notes"),
        ] {
            if n > 0 {
                if !out.is_empty() {
                    out.push_str("  ");
                }
                let _ = paint(
                    &mut out,
                    &look,
                    Paint::of(severity),
                    &format!("{} {}", symbol(severity), plural(n, one, many)),
                );
            }
        }
        out
    }

    fn first_lines(&mut self, log: &mut String, files: usize, elapsed: Duration) {
        let _ = writeln!(
            log,
            "{}  {}",
            self.counts(),
            self.dim(&format!("{} checked in {}", plural(files, "file", "files"), duration(elapsed)))
        );
        if self.live {
            return;
        }
        let items = Arc::clone(&self.items);
        for item in items.iter().take(LISTED_AT_START) {
            log.push_str(&self.line(item, "  "));
        }
        if items.len() > LISTED_AT_START {
            let more = items.len() - LISTED_AT_START;
            let _ = writeln!(
                log,
                "  {}",
                self.dim(&format!("{} more; `tx0 watch --live` or `tx0 ui` shows all", count(more)))
            );
        }
    }

    fn change_lines(&mut self, log: &mut String, checked: &Checked) {
        let what = match checked.paths.as_slice() {
            [] => "whole tree".to_owned(),
            [one] => one.clone(),
            [first, rest @ ..] => format!("{first} and {}", plural(rest.len(), "other", "others")),
        };
        let mut summary = String::new();
        if !checked.came.is_empty() {
            let _ = paint(&mut summary, &self.look(), Paint::BoldRed, &format!("+{}", checked.came.len()));
        }
        if !checked.went.is_empty() {
            if !summary.is_empty() {
                summary.push(' ');
            }
            let _ = paint(&mut summary, &self.look(), Paint::BoldGreen, &format!("-{}", checked.went.len()));
        }
        self.last = format!(
            "last change: {what}, {} new, {} gone",
            count(checked.came.len()),
            count(checked.went.len())
        );
        let mut head = String::new();
        let _ = paint(&mut head, &self.look(), Paint::Bold, &what);
        if summary.is_empty() {
            summary = self.dim("no change in findings");
        }
        let _ = writeln!(log, "{head}  {}  {summary}", self.dim(&duration(checked.elapsed)));
        if self.live {
            return;
        }
        for item in checked.came.iter().take(LISTED_PER_CHANGE) {
            log.push_str(&self.line(item, "+ "));
        }
        for item in checked.went.iter().take(LISTED_PER_CHANGE) {
            log.push_str(&self.line(item, "- "));
        }
        let hidden = checked.came.len().saturating_sub(LISTED_PER_CHANGE)
            + checked.went.len().saturating_sub(LISTED_PER_CHANGE);
        if hidden > 0 {
            let _ = writeln!(log, "  {}", self.dim(&format!("{} more", count(hidden))));
        }
    }

    /// One finding on one line, cut to the width.
    fn line(&self, item: &Item, mark: &str) -> String {
        let look = self.look();
        let finding = &item.finding;
        let place = format!("{}:{}:{}", finding.path, item.line, item.column);
        let mut plain_width = mark.len() + 2 + place.chars().count() + 2;
        let room = self.width.saturating_sub(plain_width + 2 + item.id.len() + 1).max(10);
        let message: String = if finding.message.chars().count() > room {
            let mut cut: String = finding.message.chars().take(room - 1).collect();
            cut.push('…');
            cut
        } else {
            finding.message.clone()
        };
        plain_width += message.chars().count();
        let mut out = String::new();
        match mark.trim() {
            "+" => paint(&mut out, &look, Paint::Red, mark),
            "-" => paint(&mut out, &look, Paint::Green, mark),
            _ => paint(&mut out, &look, Paint::Dim, mark),
        }
        .ok();
        let _ = paint(&mut out, &look, Paint::of(finding.severity), &symbol(finding.severity).to_string());
        out.push(' ');
        let _ = paint(&mut out, &look, Paint::Bold, &place);
        out.push_str("  ");
        out.push_str(&message);
        if plain_width + 2 + item.id.len() <= self.width {
            out.push_str("  ");
            let _ = paint(&mut out, &look, Paint::Dim, &item.id);
        }
        out.push('\n');
        out
    }

    /// The status line: what the watch does, the counts, and the keys.
    fn status_line(&self) -> String {
        let look = self.look();
        let spinner = SPINNER[self.tick % SPINNER.len()].to_string();
        let (mark, paint_of, text) = match &self.status {
            Status::Starting(since) => (spinner, Paint::Cyan, self.working(None, *since)),
            Status::Changed(what, since) => (
                spinner,
                Paint::Cyan,
                format!("change in {what} · re-checking · {}", duration(since.elapsed())),
            ),
            Status::Checking(files, since, what) => {
                (spinner, Paint::Cyan, self.working(Some((*files, what.as_deref())), *since))
            }
            Status::Done(elapsed) => (
                "●".to_owned(),
                Paint::Green,
                format!(
                    "watching {} · done in {}",
                    plural(self.indexed, "file", "files"),
                    duration(*elapsed)
                ),
            ),
            Status::Failed(message) => ("✖".to_owned(), Paint::BoldRed, message.clone()),
        };
        let mut out = String::new();
        let _ = paint(&mut out, &look, paint_of, &mark);
        out.push(' ');
        out.push_str(&text);
        let mut used = 2 + text.chars().count();
        // The counts and the keys where they fit, the keys first.
        let counts = if matches!(self.status, Status::Done(_)) { self.counts() } else { String::new() };
        let counts_width = visible_width(&counts);
        let keys_fit = |used: usize| used + 2 + KEYS.len() < self.width;
        if !counts.is_empty()
            && (keys_fit(used + 2 + counts_width) || !keys_fit(used))
            && used + 2 + counts_width < self.width
        {
            out.push_str("  ");
            out.push_str(&counts);
            used += 2 + counts_width;
        }
        if keys_fit(used) {
            out.push_str(&" ".repeat(self.width - used - KEYS.len() - 1));
            let _ = paint(&mut out, &look, Paint::Dim, KEYS);
        }
        out
    }

    /// What the engine does while it checks, from its counts: the tree being scanned or
    /// read, the files being analysed, the pass across files.
    fn working(&self, checking: Option<(usize, Option<&str>)>, since: Instant) -> String {
        let progress = &self.progress;
        let time = duration(since.elapsed());
        let prefix = match checking {
            Some((_, Some(what))) => format!("change in {what} · "),
            _ => String::new(),
        };
        let doing = match (progress.phase(), checking) {
            (Phase::Scanning, _) => match progress.scan().reading() {
                None => format!(
                    "waiting for the index: scanning the tree, {} files",
                    count(progress.scan().listed())
                ),
                Some((done, total)) => {
                    format!("waiting for the index: reading {}/{} changed files", count(done), count(total))
                }
            },
            (Phase::Analysing, _) if progress.total() > 0 => {
                let (done, total) = (progress.done().min(progress.total()), progress.total());
                let mut text = format!("checking {}/{} files", count(done), count(total));
                if let Some(slow) = progress.slow_file() {
                    let _ = write!(text, " · at {slow}");
                }
                text
            }
            (Phase::Summaries, _) => {
                let (done, total) = progress.step();
                format!("cross-file pass: reading summaries {}/{}", count(done), count(total))
            }
            (Phase::Linking, _) => "cross-file pass: linking types".to_owned(),
            (Phase::CrossFile, _) => match progress.step() {
                (done, total) if total > 0 => {
                    format!("cross-file pass {}/{} files", count(done), count(total))
                }
                _ => "cross-file pass".to_owned(),
            },
            (Phase::Report, _) => "collecting the findings".to_owned(),
            (_, Some((files, _))) => format!("checking {}", plural(files, "file", "files")),
            (_, None) => "reading the tree".to_owned(),
        };
        format!("{prefix}{doing} · {time}")
    }

    /// Redraws: in the log view, the new lines above the status line; with `--live`, the
    /// whole screen.
    fn draw(&self, terminal: &mut Terminal, log: &str, rows: usize) {
        let mut out = String::new();
        if self.live {
            out.push_str("\x1b[H");
            self.screen(&mut out, rows);
        } else {
            out.push_str("\r\x1b[2K");
            out.push_str(log);
            out.push_str(&self.status_line());
        }
        let _ = terminal.write_all(out.replace('\n', "\r\n").as_bytes());
    }

    /// The whole screen of `--live`: a header, the findings grouped by file, the footer.
    fn screen(&self, out: &mut String, rows: usize) {
        let look = self.look();
        let mut lines: Vec<String> = Vec::new();
        let mut title = String::new();
        let _ = paint(&mut title, &look, Paint::Bold, "tx0 watch");
        let _ = write!(title, "  {}", self.dim(&self.root.display().to_string()));
        lines.push(title);
        lines.push(format!("{}  {}", self.counts(), self.dim(&self.last)));
        lines.push(String::new());
        let room = rows.saturating_sub(lines.len() + 2);
        let mut body: Vec<String> = Vec::new();
        let mut path: Option<&str> = None;
        for item in self.items.iter() {
            // One line past the room shows that the rest does not fit.
            if body.len() > room {
                break;
            }
            if path != Some(item.finding.path.as_str()) {
                path = Some(item.finding.path.as_str());
                let mut header = String::new();
                let _ = paint(&mut header, &look, Paint::Bold, &item.finding.path);
                body.push(header);
            }
            let mark = if self.came.contains(&item.id) { "+ " } else { "  " };
            body.push(self.short_line(item, mark));
        }
        if body.len() > room {
            body.truncate(room.saturating_sub(1));
            let shown = body.iter().filter(|l| l.starts_with("  ")).count();
            body.push(
                self.dim(&format!("  … {} more; `tx0 ui` browses all", count(self.items.len() - shown))),
            );
        }
        lines.extend(body);
        while lines.len() < rows.saturating_sub(1) {
            lines.push(String::new());
        }
        for line in &lines {
            out.push_str(line);
            out.push_str("\x1b[K\n");
        }
        out.push_str(&self.status_line());
        out.push_str("\x1b[K");
    }

    /// A finding under its file header in `--live`: the place without the path.
    fn short_line(&self, item: &Item, mark: &str) -> String {
        let look = self.look();
        let finding = &item.finding;
        let place = format!("{}:{}", item.line, item.column);
        let used = 2 + mark.len() + 2 + place.len().max(7) + 1;
        let room = self.width.saturating_sub(used + item.id.len() + 2).max(10);
        let message: String = if finding.message.chars().count() > room {
            let mut cut: String = finding.message.chars().take(room - 1).collect();
            cut.push('…');
            cut
        } else {
            finding.message.clone()
        };
        let mut out = String::from("  ");
        let _ = paint(&mut out, &look, Paint::Red, mark);
        let _ = paint(&mut out, &look, Paint::of(finding.severity), &symbol(finding.severity).to_string());
        let _ = write!(out, " {place:<7} {message}");
        let width = used + message.chars().count();
        if width + 2 + item.id.len() <= self.width {
            out.push_str(&" ".repeat(self.width - width - item.id.len() - 1));
            let _ = paint(&mut out, &look, Paint::Dim, &item.id);
        }
        out
    }

    /// Opens the last finding that came, else the first one, in `$VISUAL` or `$EDITOR`.
    fn open(&self, terminal: &mut Terminal) -> Option<String> {
        let item = self.latest.as_ref().or_else(|| self.items.first())?;
        let editor = std::env::var("VISUAL")
            .or_else(|_| std::env::var("EDITOR"))
            .ok()
            .filter(|e| !e.trim().is_empty());
        let Some(editor) = editor else {
            return Some("set $EDITOR to open findings".to_owned());
        };
        let file = self.root.join(&item.finding.path);
        let mut words = editor.split_whitespace();
        let program = words.next()?;
        let mut command = std::process::Command::new(program);
        command.args(words);
        let name = Path::new(program).file_name().and_then(|n| n.to_str()).unwrap_or(program);
        match name {
            "code" | "code-insiders" | "codium" | "cursor" | "windsurf" => {
                command.arg("--goto").arg(format!("{}:{}:{}", file.display(), item.line, item.column));
            }
            "subl" | "zed" | "hx" | "helix" => {
                command.arg(format!("{}:{}:{}", file.display(), item.line, item.column));
            }
            _ => {
                command.arg(format!("+{}", item.line)).arg(&file);
            }
        }
        let _ = terminal.restore();
        if self.live {
            write_out("\x1b[?25h\x1b[?1049l");
        } else {
            write_out("\r\x1b[2K");
        }
        let status = command.status();
        if self.live {
            write_out("\x1b[?1049h\x1b[?25l\x1b[H\x1b[2J");
        }
        let _ = terminal.enable_raw();
        match status {
            Ok(_) => None,
            Err(error) => Some(format!("cannot start {program}: {error}")),
        }
    }
}

/// The text of a file as far as `offset` and the character there, which is all the places
/// of findings up to `offset` need; empty when it cannot be read or is not UTF-8 there.
fn read_prefix(path: &Path, offset: usize) -> String {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path)
        .and_then(|file| file.take(offset as u64 + 4).read_to_end(&mut bytes).map(drop));
    if read.is_err() {
        return String::new();
    }
    match String::from_utf8(bytes) {
        Ok(text) => text,
        // Cut inside a character at the end: the part before it.
        Err(error) if error.utf8_error().error_len().is_none() => {
            let valid = error.utf8_error().valid_up_to();
            let mut bytes = error.into_bytes();
            bytes.truncate(valid);
            String::from_utf8(bytes).unwrap_or_default()
        }
        Err(_) => String::new(),
    }
}

/// The paths of a change in a few words: one path, or the first and how many others.
fn describe(paths: &[String]) -> String {
    match paths {
        [] => "the tree".to_owned(),
        [one] => one.clone(),
        [first, rest @ ..] => format!("{first} and {}", plural(rest.len(), "other", "others")),
    }
}

/// Columns of `text` without its escape sequences.
fn visible_width(text: &str) -> usize {
    let mut width = 0;
    let mut escape = false;
    for c in text.chars() {
        match c {
            '\x1b' => escape = true,
            'm' if escape => escape = false,
            _ if escape => {}
            _ => width += 1,
        }
    }
    width
}

/// The order of [`tx0_diagnostics::sort_findings`].
fn sort_key(f: &Finding) -> (&str, tx0_diagnostics::Span, &str, tx0_fingerprint::Fingerprint) {
    (f.path.as_str(), f.span, f.rule.as_str(), f.identity)
}

/// What tells the findings of one check from those of the next.
fn place_key(item: &Item) -> (&str, tx0_fingerprint::Fingerprint) {
    (item.finding.path.as_str(), item.finding.identity)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(progress: &Arc<Progress>) -> View {
        View::new(PathBuf::from("/tree"), &Console::default(), false, Arc::clone(progress))
    }

    /// The status line without the times, which differ from run to run.
    fn status(view: &View) -> String {
        view.status_line()
            .split(" · ")
            .filter(|part| !part.chars().next().is_some_and(|c| c.is_ascii_digit()))
            .collect::<Vec<_>>()
            .join(" · ")
    }

    #[test]
    fn the_status_line_says_what_the_watch_does_at_every_moment() {
        let progress = Arc::new(Progress::default());
        let mut view = view(&progress);
        assert!(status(&view).contains("reading the tree"), "{}", status(&view));
        progress.set_phase(Phase::Scanning);
        assert!(
            status(&view).contains("waiting for the index: scanning the tree, 0 files"),
            "{}",
            status(&view)
        );
        let mut log = String::new();
        view.apply(Update::Checking(1_200), &mut log);
        progress.add_total(1_200);
        progress.set_phase(Phase::Analysing);
        progress.add_done(300, 0);
        assert!(status(&view).contains("checking 300/1 200 files"), "{}", status(&view));
        progress.set_phase(Phase::CrossFile);
        progress.set_step_total(800);
        progress.add_step(200);
        assert!(status(&view).contains("cross-file pass 200/800 files"), "{}", status(&view));
        view.status = Status::Done(Duration::from_millis(40));
        view.indexed = 1_200;
        assert!(
            view.status_line().contains("watching 1 200 files · done in 40 ms"),
            "{}",
            view.status_line()
        );
        view.apply(Update::Changed("src/a.py".into()), &mut log);
        assert!(status(&view).contains("change in src/a.py · re-checking"), "{}", status(&view));
        view.apply(Update::Unchanged, &mut log);
        assert!(status(&view).starts_with("● watching"), "{}", status(&view));
        view.apply(Update::Changed("src/a.py and 3 others".into()), &mut log);
        progress.reset();
        view.apply(Update::Checking(4), &mut log);
        progress.add_total(4);
        progress.set_phase(Phase::Analysing);
        assert!(
            status(&view).contains("change in src/a.py and 3 others · checking 0/4 files"),
            "{}",
            status(&view)
        );
    }
}
