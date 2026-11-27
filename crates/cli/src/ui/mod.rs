//! `tx0 ui`: an interactive terminal interface for browsing findings and acting on them.
//!
//! The interface runs on the main thread and only draws and reacts to keys. Checking,
//! watching and writing files happen in the [`engine`], which sends findings as they
//! change. Frames are drawn only when something changed: while nothing happens, the
//! process waits in the kernel and uses no time at all.

// Cell positions are `u16`, as terminals count them; values are limited to the screen
// before they are narrowed.
#![allow(clippy::cast_possible_truncation)]

mod engine;
mod highlight;
mod model;
mod theme;
mod view;

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::env;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use tx0_check::Checker;
use tx0_config::Tier;
use tx0_diagnostics::{Applicability, LineIndex, Severity};
use tx0_fingerprint::Fingerprint;
use tx0_tui::input::Button;
use tx0_tui::widgets::{InputAction, InputLine};
use tx0_tui::{ColorEnv, ColorMode, Event, Key, KeyCode, Mods, Mouse, MouseKind, Rect, Session};

use crate::check::{Tree, checker};
use crate::{Context, Error, Target};
use engine::{Request, Timing, Update};
use highlight::Highlighted;
use model::{Item, Model};
use theme::Theme;

pub(crate) const HELP: &str = "\
usage: tx0 ui [PATH...] [--root DIR] [--tier T]

Browse the findings of the tree in the terminal and act on them. The view follows the
files: a save shows its findings at once. PATHs limit it to some files and directories.

  --root DIR    the root of the tree, as for `tx0 check`
  --tier T      use tier T instead of the one in tx0.toml

keys:
  j k, down up    next and previous row          tab, shift-tab   next and previous pane
  n N             next and previous finding      g G, home end    first and last row
  enter, l        open the selected row          esc, h           back towards the left
  /               search the rows                o                group by file, rule,
  L               lowest level shown                              language, level, tier,
  d               new findings only, or all                       or new and existing
  f               apply the fix                  s                suppress, with a reason
  e               open in $EDITOR at the line    y                copy the finding's id
  t               next tier                      r                check everything again
  1 2 3           rule, fix and details          ?                all keys
  q               quit                           mouse            select and scroll

A fix that may change behaviour asks before it is applied. With --timings, frame and update
times and the peak memory are printed when the interface ends.

Colors follow NO_COLOR, COLORTERM and TERM. A finding is new when it is neither in the
baseline nor in the last check that `tx0 check --delta` recorded.
";

/// The keys shown by `?`.
const KEYS: &[tx0_tui::widgets::HelpSection<'static>] = &[
    tx0_tui::widgets::HelpSection {
        title: "Move",
        keys: &[
            ("j k  ↓ ↑", "next, previous row"),
            ("n N", "next, previous finding"),
            ("g G", "first, last row"),
            ("ctrl-d ctrl-u", "half a page"),
            ("tab", "next pane"),
            ("enter l", "open the row"),
            ("esc h", "back"),
            ("mouse", "select, scroll"),
        ],
    },
    tx0_tui::widgets::HelpSection {
        title: "Show",
        keys: &[
            ("/", "search the rows"),
            ("o", "group by file, rule, language, level, tier, delta"),
            ("L", "lowest level shown"),
            ("d", "new findings only"),
            ("t", "next tier"),
            ("1 2 3", "rule, fix, details"),
        ],
    },
    tx0_tui::widgets::HelpSection {
        title: "Act",
        keys: &[
            ("f", "apply the fix"),
            ("s", "suppress, with a reason"),
            ("e", "open in $EDITOR"),
            ("y", "copy the id"),
            ("r", "check again"),
            ("q", "quit"),
        ],
    },
];

/// The options of `tx0 ui`.
#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub(crate) tier: Option<Tier>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pane {
    Rows,
    Findings,
    Detail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Rule,
    Fix,
    Details,
}

/// What the keyboard is doing.
#[derive(Clone, Debug)]
pub(crate) enum Mode {
    Normal,
    Search(InputLine),
    Reason(InputLine),
    /// Waiting for y or n before applying an unsafe fix.
    Confirm,
    Help,
}

/// A file's text with what the views need of it.
pub(crate) struct Source {
    pub(crate) text: String,
    pub(crate) lines: LineIndex,
    pub(crate) highlight: Option<Highlighted>,
}

/// Regions of the last frame, for the mouse.
#[derive(Clone, Debug, Default)]
pub(crate) struct Hits {
    pub(crate) rows: Rect,
    pub(crate) findings: Rect,
    pub(crate) detail: Rect,
    pub(crate) tabs: Vec<Rect>,
}

/// The status of checking, for the status bar.
#[derive(Clone, Debug, Default)]
pub(crate) struct Status {
    pub(crate) timing: Option<Timing>,
    pub(crate) files: usize,
    pub(crate) busy: Option<(&'static str, Instant)>,
    pub(crate) note: Option<(String, Instant)>,
    pub(crate) failed: Option<String>,
    pub(crate) frame: Option<Duration>,
    pub(crate) bytes: usize,
}

pub(crate) struct App {
    pub(crate) model: Model,
    pub(crate) theme: Theme,
    pub(crate) checker: Checker,
    pub(crate) root: PathBuf,
    pub(crate) tier: Tier,
    pub(crate) focus: Pane,
    pub(crate) tab: Tab,
    pub(crate) detail_scroll: usize,
    pub(crate) mode: Mode,
    pub(crate) status: Status,
    pub(crate) hits: Hits,
    pub(crate) show_timings: bool,
    sources: HashMap<String, Source>,
    /// Paths of `sources`, oldest first.
    source_order: VecDeque<String>,
    cards: HashMap<String, String>,
    requests: Sender<Request>,
    pending_fix: Option<(String, String)>,
    quit: bool,
    /// Until when changed findings are highlighted.
    flash_until: Option<Instant>,
    /// Frame and update times in milliseconds, for `--timings`.
    frame_times: Vec<f64>,
    update_times: Vec<f64>,
}

/// How long a changed finding stays highlighted.
pub(crate) const FLASH: Duration = Duration::from_millis(900);
/// How long a message stays in the status bar.
const NOTE: Duration = Duration::from_secs(4);
/// Sources kept in memory.
const SOURCES: usize = 256;

/// Runs the interface until the user quits.
pub(crate) fn run(target: &Target, options: &Options, context: &Context) -> Result<(), Error> {
    if !tx0_sys::term::is_interactive() {
        return Err(Error::Invalid("tx0 ui needs a terminal; use tx0 check to report findings".into()));
    }
    let var = |name: &str| env::var(name).ok();
    let (term, colorterm, program, no_color) =
        (var("TERM"), var("COLORTERM"), var("TERM_PROGRAM"), var("NO_COLOR"));
    let mode = ColorMode::detect(ColorEnv {
        term: term.as_deref(),
        colorterm: colorterm.as_deref(),
        term_program: program.as_deref(),
        no_color: no_color.as_deref(),
    });
    let io = |e| Error::Io(PathBuf::from("<terminal>"), e);
    tx0_tui::restore_after_panic();
    let mut session = Session::start(mode).map_err(io)?;
    let capabilities = session.query(Duration::from_millis(150)).map_err(io)?;
    let dark = capabilities
        .background
        .map(|(r, g, b)| theme::is_dark(r, g, b))
        .or_else(|| var("COLORFGBG").and_then(|v| theme::dark_from_colorfgbg(&v)))
        .unwrap_or(true);

    let checker = checker();
    let tier = Tree::open(&target.root, &checker, context, options.tier)?.config.tier;
    let (requests, updates) = engine::spawn(target.clone(), context.clone(), options.tier, session.waker());
    let mut app = App {
        model: Model::default(),
        theme: Theme::new(dark, mode),
        checker,
        root: target.root.clone(),
        tier,
        focus: Pane::Rows,
        tab: Tab::Rule,
        detail_scroll: 0,
        mode: Mode::Normal,
        status: Status::default(),
        hits: Hits::default(),
        show_timings: context.timings,
        sources: HashMap::new(),
        source_order: VecDeque::new(),
        cards: HashMap::new(),
        requests,
        pending_fix: None,
        quit: false,
        flash_until: None,
        frame_times: Vec::new(),
        update_times: Vec::new(),
    };
    let result = app.event_loop(&mut session, &updates).map_err(io);
    drop(session);
    if context.timings {
        eprint!("{}", app.timings_report());
    }
    result
}

/// What a key asks the loop to do beyond changing the state.
enum Effect {
    None,
    Edit(String, u32, u32),
    Copy(String),
}

impl App {
    fn event_loop(&mut self, session: &mut Session, updates: &Receiver<Update>) -> std::io::Result<()> {
        let mut dirty = true;
        loop {
            while let Ok(update) = updates.try_recv() {
                self.apply(update);
                dirty = true;
            }
            if dirty || self.animating() {
                let elapsed = session.draw(|buffer| view::draw(self, buffer))?;
                self.status.frame = Some(elapsed);
                if self.frame_times.len() < 1_000_000 {
                    self.frame_times.push(elapsed.as_secs_f64() * 1000.0);
                }
                self.status.bytes = session.last_output_len();
                dirty = false;
            }
            if self.quit {
                return Ok(());
            }
            let timeout = self.next_tick();
            let polled = session.poll(timeout)?;
            dirty |= polled.resized || polled.woken;
            for event in polled.events {
                dirty = true;
                match self.handle(&event) {
                    Effect::None => {}
                    Effect::Copy(text) => {
                        session.write_raw(&osc52(&text))?;
                        self.note(format!("copied {text}"));
                    }
                    Effect::Edit(path, line, column) => {
                        session.suspend()?;
                        let result = open_editor(&self.root, &path, line, column);
                        session.resume()?;
                        if let Err(error) = result {
                            self.note(error);
                        }
                    }
                }
            }
        }
    }

    /// Whether something moves on screen, which needs frames without input.
    fn animating(&self) -> bool {
        self.status.busy.is_some() || self.flash_until.is_some_and(|t| Instant::now() < t)
    }

    /// When to draw next without input: soon while animating, at the end of a message,
    /// never otherwise.
    fn next_tick(&self) -> Option<Duration> {
        if self.animating() {
            return Some(Duration::from_millis(16));
        }
        self.status.note.as_ref().map(|(_, at)| NOTE.saturating_sub(at.elapsed()) + Duration::from_millis(5))
    }

    /// Frame times, update times and memory, printed after the session with `--timings`.
    fn timings_report(&self) -> String {
        let summary = |name: &str, values: &[f64]| {
            if values.is_empty() {
                return format!("{name}: none\n");
            }
            let mut sorted = values.to_vec();
            sorted.sort_by(f64::total_cmp);
            let at = |percent: usize| sorted[(sorted.len() - 1) * percent / 100];
            let count = u32::try_from(sorted.len()).unwrap_or(u32::MAX);
            let mean = sorted.iter().sum::<f64>() / f64::from(count);
            format!(
                "{name}: {} times, mean {mean:.2} ms, median {:.2} ms, 95th percentile {:.2} ms, max {:.2} ms\n",
                sorted.len(),
                at(50),
                at(95),
                at(100)
            )
        };
        let mut out = summary("frames", &self.frame_times);
        out.push_str(&summary("updates after changes", &self.update_times));
        let _ = writeln!(out, "findings: {}", self.model.items.len());
        if let Some(peak) = peak_memory() {
            let _ = writeln!(out, "peak memory: {} MiB", peak / 1024);
        }
        out
    }

    pub(crate) fn note(&mut self, text: String) {
        self.status.note = Some((text, Instant::now()));
    }

    fn item(&self, finding: tx0_diagnostics::Finding, id: String, fresh: bool) -> Item {
        let language = self
            .checker
            .packs()
            .iter()
            .find(|p| p.handles(&finding.path))
            .map_or("other", |p| p.language.name);
        let tier = self.checker.catalog().rule(&finding.rule).map_or(Tier::Default, |r| r.tier);
        Item { finding, id, fresh, language, tier, appeared: None }
    }

    fn apply(&mut self, update: Update) {
        match update {
            Update::All { findings, ids, fresh, timing, files } => {
                let first = self.model.items.is_empty() && self.status.timing.is_none();
                let before: HashSet<String> = self.model.items.iter().map(|i| i.id.clone()).collect();
                let now = Instant::now();
                let mut flash = false;
                let items: Vec<Item> = findings
                    .into_iter()
                    .zip(ids)
                    .zip(fresh)
                    .map(|((finding, id), fresh)| {
                        let mut item = self.item(finding, id, fresh);
                        if !first && !before.contains(&item.id) {
                            item.appeared = Some(now);
                            flash = true;
                        }
                        item
                    })
                    .collect();
                if flash {
                    self.flash_until = Some(now + FLASH);
                }
                self.model.replace(items);
                self.sources.clear();
                self.status.timing = Some(timing);
                self.status.files = files;
                self.status.busy = None;
            }
            Update::Files { replaced, timing } => {
                self.update_times.push(timing.millis);
                let now = Instant::now();
                let anchor = self.model.anchor();
                let mut items = std::mem::take(&mut self.model.items);
                for (path, findings, flags, ids) in replaced {
                    self.sources.remove(&path);
                    let start = items.partition_point(|i| i.finding.path.as_str() < path.as_str());
                    let end = start + items[start..].partition_point(|i| i.finding.path == path);
                    // Findings that were in the file before keep their state; new ones flash.
                    let before: BTreeMap<Fingerprint, Option<Instant>> =
                        items[start..end].iter().map(|i| (i.finding.identity, i.appeared)).collect();
                    let new: Vec<Item> = findings
                        .into_iter()
                        .zip(flags)
                        .zip(ids)
                        .map(|((finding, fresh), id)| {
                            let appeared = before.get(&finding.identity).copied().unwrap_or(Some(now));
                            Item { appeared, ..self.item(finding, id, fresh) }
                        })
                        .collect();
                    if new.iter().any(|i| i.appeared == Some(now)) {
                        self.flash_until = Some(now + FLASH);
                    }
                    items.splice(start..end, new);
                }
                self.model.replace_at(items, anchor);
                self.status.timing = Some(timing);
            }
            Update::Ids(ids) => {
                if ids.len() == self.model.items.len() {
                    for (item, id) in self.model.items.iter_mut().zip(ids) {
                        item.id = id;
                    }
                }
            }
            Update::Busy(what) => self.status.busy = Some((what, Instant::now())),
            Update::Note(text) => {
                self.status.busy = None;
                self.note(text);
            }
            Update::Failed(text) => {
                self.status.busy = None;
                self.status.failed = Some(text);
            }
        }
    }

    /// The text of a file, read once and kept for a while.
    pub(crate) fn source(&mut self, path: &str, highlighted: bool) -> Option<&Source> {
        if !self.sources.contains_key(path) {
            while self.sources.len() >= SOURCES {
                let Some(oldest) = self.source_order.pop_front() else { break };
                self.sources.remove(&oldest);
            }
            let text = std::fs::read_to_string(self.root.join(path)).ok()?;
            self.source_order.retain(|p| p != path);
            self.source_order.push_back(path.to_owned());
            let lines = LineIndex::new(&text);
            self.sources.insert(path.to_owned(), Source { text, lines, highlight: None });
        }
        if highlighted && self.sources.get(path).is_some_and(|s| s.highlight.is_none()) {
            let pack = self.checker.packs().iter().find(|p| p.handles(path));
            let source = self.sources.get_mut(path)?;
            source.highlight = Some(pack.map(|p| highlight::highlight(p, &source.text)).unwrap_or_default());
        }
        self.sources.get(path)
    }

    /// The rule card of `explain`, kept per rule.
    pub(crate) fn card(&mut self, rule: &str) -> &str {
        if !self.cards.contains_key(rule) {
            let text = if rule == tx0_rule::SUPPRESSION_RULE {
                "tx0/core:suppression\nfinds: suppression comments that cannot be read, give no reason, have expired or match no finding\nfix: correct or remove the comment\n".to_owned()
            } else {
                crate::explain::rule_card(&self.checker, rule).unwrap_or_else(|e| e.to_string())
            };
            self.cards.insert(rule.to_owned(), text);
        }
        &self.cards[rule]
    }

    fn send(&mut self, request: Request) {
        if let Request::Rerun | Request::Tier(_) = request {
            self.status.busy = Some(("checking", Instant::now()));
        }
        if self.requests.send(request).is_err() {
            self.status.failed = Some("the checking thread stopped".into());
        }
    }

    fn handle(&mut self, event: &Event) -> Effect {
        match event {
            Event::Key(key) => self.key(*key),
            Event::Mouse(mouse) => {
                self.mouse(*mouse);
                Effect::None
            }
            Event::Paste(text) => {
                if let Mode::Search(line) | Mode::Reason(line) = &mut self.mode {
                    line.insert(text);
                    if matches!(self.mode, Mode::Search(_)) {
                        self.search_changed();
                    }
                }
                Effect::None
            }
            Event::Focus(_) | Event::Reply(_) => Effect::None,
        }
    }

    fn search_changed(&mut self) {
        if let Mode::Search(line) = &self.mode {
            let query = line.text.clone();
            self.model.search(&query);
            // The best match comes first; start there.
            self.model.rows_state = tx0_tui::widgets::ListState::default();
            self.model.findings_state = tx0_tui::widgets::ListState::default();
        }
    }

    fn key(&mut self, key: Key) -> Effect {
        if self.modal_key(key) {
            return Effect::None;
        }
        self.normal_key(key)
    }

    /// Keys while typing, confirming or reading the help; true when the key was taken.
    fn modal_key(&mut self, key: Key) -> bool {
        match &mut self.mode {
            Mode::Search(line) => match line.handle(key) {
                InputAction::Submit => {
                    self.mode = Mode::Normal;
                    self.focus = Pane::Rows;
                }
                InputAction::Cancel => {
                    self.mode = Mode::Normal;
                    self.model.filters.query.clear();
                    self.model.rebuild();
                }
                InputAction::Changed => self.search_changed(),
                InputAction::Moved => {}
                InputAction::Ignored => match key.code {
                    KeyCode::Down => self.model.move_row(1),
                    KeyCode::Up => self.model.move_row(-1),
                    _ => {}
                },
            },
            Mode::Reason(line) => match line.handle(key) {
                InputAction::Submit => {
                    let reason = line.text.trim().to_owned();
                    self.mode = Mode::Normal;
                    if reason.is_empty() {
                        self.note("a suppression needs a reason".into());
                    } else if let Some(item) = self.model.selected_item() {
                        let (id, path) = (item.id.clone(), item.finding.path.clone());
                        self.send(Request::Suppress { id, path, reason });
                    }
                }
                InputAction::Cancel => self.mode = Mode::Normal,
                _ => {}
            },
            Mode::Confirm => {
                if key.is_char('y') {
                    if let Some((id, path)) = self.pending_fix.take() {
                        self.send(Request::Fix { id, path, unsafe_too: true });
                    }
                } else {
                    self.pending_fix = None;
                    self.note("not fixed".into());
                }
                self.mode = Mode::Normal;
            }
            Mode::Help => {
                if key.code == KeyCode::Esc || key.is_char('?') || key.is_char('q') {
                    self.mode = Mode::Normal;
                }
            }
            Mode::Normal => return false,
        }
        true
    }

    /// Keys of the normal mode: moving, showing and acting.
    fn normal_key(&mut self, key: Key) -> Effect {
        if key.is_ctrl('c') || key.is_char('q') {
            self.quit = true;
            return Effect::None;
        }
        let page = isize::try_from(usize::from(self.list_height()) / 2).unwrap_or(10).max(1);
        match key.code {
            KeyCode::Char('?') => self.mode = Mode::Help,
            KeyCode::Char('/') => {
                self.mode = Mode::Search(InputLine::new(&self.model.filters.query));
                self.focus = Pane::Rows;
            }
            KeyCode::Tab => self.focus = self.next_pane(true),
            KeyCode::BackTab => self.focus = self.next_pane(false),
            KeyCode::Char('j') | KeyCode::Down => self.move_selection(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_selection(-1),
            KeyCode::Char('d') if key.mods.contains(Mods::CTRL) => self.move_selection(page),
            KeyCode::Char('u') if key.mods.contains(Mods::CTRL) => self.move_selection(-page),
            KeyCode::PageDown => self.move_selection(page * 2),
            KeyCode::PageUp => self.move_selection(-page * 2),
            KeyCode::Char('g') | KeyCode::Home => self.move_selection(isize::MIN / 2),
            KeyCode::Char('G') | KeyCode::End => self.move_selection(isize::MAX / 2),
            KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => {
                self.focus = match self.focus {
                    Pane::Rows => Pane::Findings,
                    Pane::Findings | Pane::Detail => Pane::Detail,
                };
            }
            KeyCode::Esc | KeyCode::Char('h') | KeyCode::Left => {
                if self.focus == Pane::Rows && !self.model.filters.query.is_empty() {
                    self.model.filters.query.clear();
                    self.model.rebuild();
                }
                self.focus = match self.focus {
                    Pane::Detail => Pane::Findings,
                    Pane::Findings | Pane::Rows => Pane::Rows,
                };
            }
            KeyCode::Char('n') => self.step(true),
            KeyCode::Char('N') => self.step(false),
            KeyCode::Char('o') => {
                let next = self.model.group().next();
                self.model.set_group(next);
                self.note(format!("grouped by {}", next.title().to_lowercase()));
            }
            KeyCode::Char('L') => {
                self.model.filters.level = match self.model.filters.level {
                    None => Some(Severity::Warning),
                    Some(Severity::Warning) => Some(Severity::Error),
                    Some(_) => None,
                };
                self.model.rebuild();
                let shown = self.model.filters.level.map_or("all levels", Severity::as_str);
                self.note(format!(
                    "showing {shown}{}",
                    if shown == "all levels" { "" } else { " and above" }
                ));
            }
            KeyCode::Char('d') => {
                self.model.filters.only_new = !self.model.filters.only_new;
                self.model.rebuild();
                self.note(if self.model.filters.only_new {
                    "new findings only".into()
                } else {
                    "all findings".into()
                });
            }
            KeyCode::Char('t') => {
                let i = Tier::ALL.iter().position(|t| *t == self.tier).unwrap_or(0);
                self.tier = Tier::ALL[(i + 1) % Tier::ALL.len()];
                let tier = self.tier;
                self.send(Request::Tier(tier));
            }
            KeyCode::Char('r') => self.send(Request::Rerun),
            KeyCode::Char('1') => self.set_tab(Tab::Rule),
            KeyCode::Char('2') => self.set_tab(Tab::Fix),
            KeyCode::Char('3') => self.set_tab(Tab::Details),
            KeyCode::Char('f') => self.fix(),
            KeyCode::Char('s') => {
                if self.model.selected_item().is_some() {
                    self.mode = Mode::Reason(InputLine::default());
                }
            }
            KeyCode::Char('y') => {
                if let Some(item) = self.model.selected_item() {
                    return Effect::Copy(item.id.clone());
                }
            }
            KeyCode::Char('e') => {
                if let Some(item) = self.model.selected_item() {
                    let (path, start) = (item.finding.path.clone(), item.finding.span.start);
                    let (line, column) = self.source(&path, false).map_or((1, 1), |s| {
                        let p = s.lines.position(&s.text, start);
                        (p.line + 1, p.column_utf8 + 1)
                    });
                    return Effect::Edit(path, line, column);
                }
            }
            _ => {}
        }
        Effect::None
    }

    fn set_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.detail_scroll = 0;
    }

    fn step(&mut self, forward: bool) {
        self.model.step(forward);
        self.detail_scroll = 0;
        if self.focus == Pane::Rows {
            self.focus = Pane::Findings;
        }
    }

    fn fix(&mut self) {
        let Some(item) = self.model.selected_item() else { return };
        let (id, path) = (item.id.clone(), item.finding.path.clone());
        match item.finding.fix.as_ref().map(|f| f.applicability) {
            None => self.note("this finding has no fix; see the rule (1) for what to do".into()),
            Some(Applicability::Suggestion) => {
                self.set_tab(Tab::Fix);
                self.note("the fix is a suggestion to complete by hand".into());
            }
            Some(Applicability::Safe) => self.send(Request::Fix { id, path, unsafe_too: false }),
            Some(Applicability::Unsafe) => {
                self.set_tab(Tab::Fix);
                self.pending_fix = Some((id, path));
                self.mode = Mode::Confirm;
            }
        }
    }

    fn next_pane(&self, forward: bool) -> Pane {
        match (self.focus, forward) {
            (Pane::Rows, true) | (Pane::Detail, false) => Pane::Findings,
            (Pane::Findings, true) | (Pane::Rows, false) => Pane::Detail,
            (Pane::Detail, true) | (Pane::Findings, false) => Pane::Rows,
        }
    }

    fn list_height(&self) -> u16 {
        match self.focus {
            Pane::Rows => self.hits.rows.height,
            Pane::Findings => self.hits.findings.height,
            Pane::Detail => self.hits.detail.height,
        }
    }

    fn move_selection(&mut self, delta: isize) {
        match self.focus {
            Pane::Rows => self.model.move_row(delta),
            Pane::Findings => {
                let len = self.model.selected_row().map_or(0, |r| r.items.len());
                self.model.findings_state.move_by(delta, len);
            }
            Pane::Detail => {
                self.detail_scroll = self.detail_scroll.saturating_add_signed(delta);
                return;
            }
        }
        self.detail_scroll = 0;
    }

    fn mouse(&mut self, mouse: Mouse) {
        let Mouse { kind, x, y, .. } = mouse;
        let scroll = match kind {
            MouseKind::ScrollDown => 3,
            MouseKind::ScrollUp => -3,
            _ => 0,
        };
        let (rows, findings, detail) = (self.hits.rows, self.hits.findings, self.hits.detail);
        if scroll != 0 {
            if rows.contains(x, y) {
                let len = self.model.rows.len();
                self.model.rows_state.scroll_by(scroll, usize::from(rows.height), len);
            } else if findings.contains(x, y) {
                let len = self.model.selected_row().map_or(0, |r| r.items.len());
                self.model.findings_state.scroll_by(scroll, usize::from(findings.height), len);
            } else if detail.contains(x, y) {
                self.detail_scroll = self.detail_scroll.saturating_add_signed(scroll);
            }
            return;
        }
        if kind != MouseKind::Down(Button::Left) {
            return;
        }
        if let Some(i) = self.hits.tabs.iter().position(|r| r.contains(x, y)) {
            self.set_tab([Tab::Rule, Tab::Fix, Tab::Details][i.min(2)]);
        } else if rows.contains(x, y) {
            self.focus = Pane::Rows;
            let index = self.model.rows_state.offset + usize::from(y - rows.y);
            if index < self.model.rows.len() && index != self.model.rows_state.selected {
                self.model.rows_state.selected = index;
                self.model.findings_state = tx0_tui::widgets::ListState::default();
            }
        } else if findings.contains(x, y) {
            self.focus = Pane::Findings;
            let index = self.model.findings_state.offset + usize::from(y - findings.y);
            let len = self.model.selected_row().map_or(0, |r| r.items.len());
            if index < len {
                self.model.findings_state.selected = index;
                self.detail_scroll = 0;
            }
        } else if detail.contains(x, y) {
            self.focus = Pane::Detail;
        }
    }
}

/// The peak resident memory of the process in KiB, where the system reports it.
fn peak_memory() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// Opens `path` at a line in the user's editor: `$VISUAL`, `$EDITOR` or `vi`.
fn open_editor(root: &std::path::Path, path: &str, line: u32, column: u32) -> Result<(), String> {
    let editor = env::var("VISUAL").ok().filter(|v| !v.trim().is_empty()).or_else(|| env::var("EDITOR").ok());
    let editor = editor.filter(|v| !v.trim().is_empty()).unwrap_or_else(|| "vi".into());
    let mut words = editor.split_whitespace();
    let program = words.next().unwrap_or("vi");
    let mut command = std::process::Command::new(program);
    command.args(words).current_dir(root);
    let name = std::path::Path::new(program).file_name().and_then(|n| n.to_str()).unwrap_or(program);
    match name {
        "code" | "code-insiders" | "codium" | "cursor" | "windsurf" => {
            command.arg("--goto").arg(format!("{path}:{line}:{column}"));
        }
        "subl" | "zed" | "hx" | "helix" => {
            command.arg(format!("{path}:{line}:{column}"));
        }
        _ => {
            command.arg(format!("+{line}")).arg(path);
        }
    }
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{editor} exited with {status}")),
        Err(error) => Err(format!("cannot start {editor}: {error}")),
    }
}

/// The OSC 52 sequence that puts `text` on the clipboard of terminals that allow it.
fn osc52(text: &str) -> Vec<u8> {
    let mut out = b"\x1b]52;c;".to_vec();
    out.extend_from_slice(base64(text.as_bytes()).as_bytes());
    out.push(0x07);
    out
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_encoding() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"1a2b3c4d"), "MWEyYjNjNGQ=");
    }
}
