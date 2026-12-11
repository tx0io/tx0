//! The state of `tx0 ui` and what keys, clicks and the engine's updates do to it.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use tx0_check::Checker;
use tx0_config::edit::RuleScope;
use tx0_config::{Area, Level, Tier};
use tx0_diagnostics::{Applicability, Finding, LineIndex, Severity};
use tx0_fingerprint::Fingerprint;

use tx0_toml::Value;

use super::command::{self, Argument, Prompt};
use super::engine::{Request, Timing, Update, Watch};
use super::highlight::{self, Highlighted};
use super::input::{Edited, Line};
use super::model::{Item, Key, Model, Scope, short_rule};
use super::settings::{self, Edit, Section, Settings};
use super::theme::Theme;
use super::views::{Anchor, Kind, ListState, OverviewPane, View};
use crate::check::CONFIG_FILE;

/// How long a changed finding stays highlighted.
pub(crate) const FLASH: Duration = Duration::from_millis(1200);
/// How long a message stays in the status line.
pub(crate) const NOTE: Duration = Duration::from_secs(5);
/// Sources kept in memory.
const SOURCES: usize = 256;
/// Bytes the sources kept may take, by [`source_weight`]; past that the oldest go.
const SOURCE_BYTES: usize = 256 << 20;
/// How many totals the sparkline of the overview remembers.
const HISTORY: usize = 60;

/// An estimate of the bytes a source takes with its line index and highlighting.
fn source_weight(text: &str) -> usize {
    256 + text.len() * 4
}

/// The text of a file to show, if it can be read and is no larger than the checks read
/// ([`tx0_check::MAX_FILE_BYTES`]).
pub(crate) fn read_source(path: &std::path::Path) -> Option<String> {
    use std::io::Read as _;
    let file = std::fs::File::open(path).ok()?;
    let mut text = String::new();
    file.take(tx0_check::MAX_FILE_BYTES + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= tx0_check::MAX_FILE_BYTES).then_some(text)
}

/// What the keyboard is doing.
#[derive(Clone, Debug)]
pub(crate) enum Mode {
    Normal,
    /// Typing the filter of the current list.
    Filter(Line),
    /// Typing a command after `:`.
    Command(Prompt),
    /// A prefix key was pressed; the popup shows what can follow.
    Prefix(char),
    Help(usize),
    /// Typing the reason of a suppression.
    Reason(Line),
    Confirm(Confirm),
    Menu(Menu),
    /// Typing the value of a setting.
    Edit {
        line: Line,
        edit: Edit,
        label: String,
    },
    /// The first-run popup.
    Welcome,
}

/// Something that waits for a yes, with the diff of what it writes.
#[derive(Clone, Debug)]
pub(crate) enum Confirm {
    Fix { id: String, path: String, diff: Vec<(char, String)> },
    Config { text: String, diff: Vec<(char, String)>, what: String },
}

#[derive(Clone, Debug)]
pub(crate) struct Menu {
    pub(crate) title: String,
    pub(crate) entries: Vec<MenuEntry>,
    pub(crate) selected: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct MenuEntry {
    pub(crate) key: char,
    pub(crate) label: String,
    pub(crate) action: MenuAction,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum MenuAction {
    Fix,
    Suppress,
    Editor,
    Copy,
    /// Turns the selected finding's rule off for these paths, or the project.
    RuleOff(RuleScope),
    /// Sets the selected finding's rule to a level for the project.
    Level(Level),
    ShowRule,
    /// A value for a setting with a few choices.
    Choose(Edit, String),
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
    pub(crate) list: Rect,
    pub(crate) preview: Rect,
    pub(crate) divider: Option<u16>,
    pub(crate) body: Rect,
    pub(crate) tiles: Vec<Rect>,
    pub(crate) top_rules: Rect,
    pub(crate) top_files: Rect,
    pub(crate) crumbs: Vec<(Rect, usize)>,
    pub(crate) hints: Vec<(Rect, KeyEvent)>,
    pub(crate) popup: Rect,
    pub(crate) menu: Vec<(Rect, usize)>,
    pub(crate) candidates: Vec<(Rect, usize)>,
    pub(crate) sections: Rect,
    pub(crate) rows: Rect,
    pub(crate) code: Rect,
}

/// The status of checking, for the header.
#[derive(Clone, Debug, Default)]
pub(crate) struct Status {
    pub(crate) timing: Option<Timing>,
    pub(crate) files: usize,
    pub(crate) busy: Option<(&'static str, Instant)>,
    /// Files checked so far and in all, during the first check.
    pub(crate) progress: Option<(usize, usize)>,
    /// What the engine counts while it works, read for each frame.
    pub(crate) counts: Option<std::sync::Arc<tx0_check::Progress>>,
    /// The rate of the analysis over the last frames, for the time left.
    pub(crate) clock: crate::progress::Clock,
    pub(crate) note: Option<(String, Instant)>,
    pub(crate) failed: Option<String>,
    pub(crate) watch: Watch,
    /// Why `tx0.toml` cannot be read, while it cannot.
    pub(crate) config: Option<String>,
    pub(crate) frame: Option<Duration>,
    /// Frames drawn, which turns the spinner.
    pub(crate) frames: u64,
    /// The total after each check, for the sparkline.
    pub(crate) history: VecDeque<usize>,
    /// The total after the first check.
    pub(crate) first_total: Option<usize>,
}

/// What a key asks the loop to do beyond changing the state.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    None,
    Edit(String, u32, u32),
    Copy(String),
}

/// How many tiles the overview has: one for each theme.
const THEME_COUNT: usize = tx0_config::packs::THEMES.len();

pub(crate) struct App {
    pub(crate) model: Model,
    pub(crate) theme: Theme,
    pub(crate) checker: Checker,
    pub(crate) root: PathBuf,
    pub(crate) tier: Tier,
    /// The tier given with `--tier`.
    pub(crate) flag_tier: Option<Tier>,
    pub(crate) stack: Vec<View>,
    pub(crate) mode: Mode,
    pub(crate) status: Status,
    pub(crate) hits: Hits,
    /// The share of the width the list takes beside the code, in percent.
    pub(crate) split: u16,
    dragging: bool,
    /// The last click, for double clicks.
    last_click: Option<(u16, u16, Instant)>,
    sources: HashMap<String, Source>,
    source_order: VecDeque<String>,
    /// The sum of the weights of `sources`.
    source_bytes: usize,
    /// Where highlighting is sent to be done off this thread, with the paths sent; without
    /// it, files are highlighted when drawn.
    pub(crate) highlighter: Option<Sender<(String, Option<String>)>>,
    highlighting: HashSet<String>,
    unreadable: HashSet<String>,
    requests: Sender<Request>,
    pub(crate) quit: bool,
    /// Until when changed findings are highlighted.
    pub(crate) flash_until: Option<Instant>,
    /// Whether the first-run popup is still to be read, and the file that remembers it.
    pub(crate) hint_file: Option<PathBuf>,
    /// Frame and update times in milliseconds, for `--timings`.
    pub(crate) frame_times: Vec<f64>,
    pub(crate) update_times: Vec<f64>,
    pub(crate) input_latency: Vec<f64>,
    /// The slowest inputs, with what they were.
    pub(crate) slowest: Vec<(f64, String)>,
    /// The ids of the rules of the catalog, for completion.
    catalog_rules: Vec<String>,
    /// The pack of each interned rule, worked out once per rule.
    rule_packs: Vec<Option<u8>>,
}

impl App {
    pub(crate) fn new(
        checker: Checker,
        theme: Theme,
        root: PathBuf,
        tier: Tier,
        requests: Sender<Request>,
    ) -> Self {
        let catalog_rules = checker.catalog().rules().map(|r| r.id.clone()).collect();
        Self {
            model: Model::default(),
            theme,
            checker,
            root,
            tier,
            flag_tier: None,
            stack: vec![View::new(Kind::Overview, Scope::default())],
            mode: Mode::Normal,
            status: Status::default(),
            hits: Hits::default(),
            split: 46,
            dragging: false,
            last_click: None,
            sources: HashMap::new(),
            source_order: VecDeque::new(),
            source_bytes: 0,
            highlighter: None,
            highlighting: HashSet::new(),
            unreadable: HashSet::new(),
            requests,
            quit: false,
            flash_until: None,
            hint_file: None,
            frame_times: Vec::new(),
            update_times: Vec::new(),
            input_latency: Vec::new(),
            slowest: Vec::new(),
            catalog_rules,
            rule_packs: Vec::new(),
        }
    }

    pub(crate) fn view(&self) -> &View {
        self.stack.last().expect("the overview is always there")
    }

    pub(crate) fn view_mut(&mut self) -> &mut View {
        self.stack.last_mut().expect("the overview is always there")
    }

    pub(crate) fn note(&mut self, text: impl Into<String>) {
        self.status.note = Some((text.into(), Instant::now()));
    }

    /// The message shown now, if one is still fresh.
    pub(crate) fn current_note(&self) -> Option<&str> {
        self.status.note.as_ref().filter(|(_, at)| at.elapsed() < NOTE).map(|(text, _)| text.as_str())
    }

    /// Whether something moves on screen, which needs frames without input.
    pub(crate) fn animating(&self) -> bool {
        self.status.busy.is_some() || self.flash_until.is_some_and(|t| Instant::now() < t)
    }

    /// Work left between frames: a search that is not done.
    pub(crate) fn working(&self) -> bool {
        self.view().searching() || self.view().built != Some(self.model.version)
    }

    /// Brings the current view up to date and searches on until `deadline`.
    pub(crate) fn tick(&mut self, deadline: Instant) {
        let model = &self.model;
        let view = self.stack.last_mut().expect("the overview is always there");
        view.refresh(model);
        view.run_search(model, Some(deadline));
        let len = view.len();
        view.list.select(view.list.selected, len);
        if let Some(settings) = &mut view.settings
            && self.status.config.is_none()
            && settings.error.is_some()
        {
            settings.reload(&self.root, self.checker.catalog());
        }
    }

    fn item(&mut self, finding: Finding, id: String, fresh: bool) -> Item {
        let catalog = self.checker.catalog();
        let info = catalog.rule(&finding.rule);
        let area = info.map_or(Area::Maintainability, tx0_config::RuleInfo::area);
        let tier = info.map_or(Tier::Default, |r| r.tier);
        let language = self
            .checker
            .packs()
            .iter()
            .find(|p| p.handles(&finding.path))
            .map_or("other", |p| p.language.name);
        let depth = info.map_or(tx0_config::Depth::Fast, |r| r.depth);
        let rule = self.model.rules.intern(&finding.rule);
        if self.rule_packs.len() <= rule as usize {
            self.rule_packs.resize(rule as usize + 1, None);
        }
        let pack = *self.rule_packs[rule as usize].get_or_insert_with(|| {
            super::model::pack_index(info.map_or("reliability/logic", |r| r.pack().id))
        });
        let file = self.model.files.intern(&finding.path);
        let language = self.model.languages.intern(language);
        Item { finding, id, fresh, area, rule, file, language, tier, pack, depth, appeared: None }
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn apply(&mut self, update: Update) {
        match update {
            Update::All { findings, ids, fresh, timing, files, tier } => {
                // The first check flashes nothing, also when parts of it were shown already.
                let first = self.status.timing.is_none();
                let before: HashSet<Fingerprint> =
                    self.model.items.iter().map(|i| i.finding.identity).collect();
                let appeared: HashMap<Fingerprint, Instant> = self
                    .model
                    .items
                    .iter()
                    .filter_map(|i| i.appeared.map(|at| (i.finding.identity, at)))
                    .collect();
                let now = Instant::now();
                let mut flash = false;
                let mut items = Vec::with_capacity(findings.len());
                for ((finding, id), fresh) in findings.into_iter().zip(ids).zip(fresh) {
                    let mut item = self.item(finding, id, fresh);
                    if !first {
                        item.appeared = appeared.get(&item.finding.identity).copied();
                        if !before.contains(&item.finding.identity) {
                            item.appeared = Some(now);
                            flash = true;
                        }
                    }
                    items.push(item);
                }
                if flash {
                    self.flash_until = Some(now + FLASH);
                }
                self.model.set_items(items);
                self.sources.clear();
                self.source_bytes = 0;
                self.highlighting.clear();
                self.unreadable.clear();
                self.status.timing = Some(timing);
                self.status.files = files;
                self.status.busy = None;
                self.status.progress = None;
                self.tier = tier;
                self.record_total();
            }
            Update::Part { findings, ids, fresh, done, of } => {
                let mut items = std::mem::take(&mut self.model.items);
                for ((finding, id), fresh) in findings.into_iter().zip(ids).zip(fresh) {
                    items.push(self.item(finding, id, fresh));
                }
                self.model.set_items(items);
                self.status.progress = Some((done, of));
            }
            Update::Files { replaced, timing } => {
                if self.update_times.len() < 1_000_000 {
                    self.update_times.push(timing.millis);
                }
                // A save shows that it was seen, even when its findings stay the same, but
                // does not cover what a fix or a suppression just said.
                let what = match replaced.as_slice() {
                    [] => String::new(),
                    [(path, ..)] => path.clone(),
                    [(path, ..), rest @ ..] => format!("{path} and {} more", rest.len()),
                };
                if !what.is_empty() && self.current_note().is_none() {
                    self.note(format!("Checked {what} again in {}.", super::draw::millis(timing.millis)));
                }
                let now = Instant::now();
                let mut items = std::mem::take(&mut self.model.items);
                for (path, findings, flags, ids) in replaced {
                    self.forget_source(&path);
                    let start = items.partition_point(|i| i.finding.path.as_str() < path.as_str());
                    let end = start + items[start..].partition_point(|i| i.finding.path == path);
                    // Findings that were in the file before keep their state; new ones flash.
                    let before: HashMap<Fingerprint, Option<Instant>> =
                        items[start..end].iter().map(|i| (i.finding.identity, i.appeared)).collect();
                    let mut new = Vec::new();
                    for ((finding, fresh), id) in findings.into_iter().zip(flags).zip(ids) {
                        let appeared = before.get(&finding.identity).copied().unwrap_or(Some(now));
                        let mut item = self.item(finding, id, fresh);
                        item.appeared = appeared;
                        new.push(item);
                    }
                    if new.iter().any(|i| i.appeared == Some(now)) {
                        self.flash_until = Some(now + FLASH);
                    }
                    items.splice(start..end, new);
                }
                self.model.set_items(items);
                self.status.timing = Some(timing);
                self.status.busy = None;
                self.record_total();
            }
            Update::Idle => self.status.busy = None,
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
            Update::Watch(watch) => self.status.watch = watch,
            Update::Config(error) => {
                if error.is_none() && self.status.config.is_some() {
                    self.note("tx0.toml reads again; its settings are in use.");
                }
                self.status.config = error;
                self.reload_settings();
            }
            Update::Failed(text) => {
                self.status.busy = None;
                self.status.failed = Some(text);
            }
        }
    }

    fn record_total(&mut self) {
        let total = self.model.stats.unfiltered;
        self.status.first_total.get_or_insert(total);
        if self.status.history.back() != Some(&total) || self.status.history.is_empty() {
            self.status.history.push_back(total);
        }
        while self.status.history.len() > HISTORY {
            self.status.history.pop_front();
        }
    }

    fn reload_settings(&mut self) {
        let root = self.root.clone();
        for view in &mut self.stack {
            if let Some(settings) = &mut view.settings {
                settings.reload(&root, self.checker.catalog());
            }
        }
    }

    /// The text of a file, kept for a while. With a worker, a file not read yet is read
    /// and highlighted there, and `None` comes back until it is done; a large file never
    /// holds up a frame. Without one, it is read here.
    pub(crate) fn source(&mut self, path: &str, highlighted: bool) -> Option<&Source> {
        if !self.sources.contains_key(path) {
            if let Some(worker) = &self.highlighter {
                if !self.unreadable.contains(path) && self.highlighting.insert(path.to_owned()) {
                    let _ = worker.send((path.to_owned(), None));
                }
                return None;
            }
            self.load_now(path)?;
        }
        if highlighted && self.sources.get(path).is_some_and(|s| s.highlight.is_none()) {
            if let Some(worker) = &self.highlighter {
                if self.highlighting.insert(path.to_owned()) {
                    let text = self.sources.get(path)?.text.clone();
                    let _ = worker.send((path.to_owned(), Some(text)));
                }
            } else {
                let pack = self.checker.packs().iter().find(|p| p.handles(path));
                let source = self.sources.get_mut(path)?;
                source.highlight =
                    Some(pack.map(|p| highlight::highlight(p, &source.text)).unwrap_or_default());
            }
        }
        self.sources.get(path)
    }

    /// The text of a file now, read here if it is not kept, for actions that need it.
    pub(crate) fn source_now(&mut self, path: &str) -> Option<&Source> {
        if !self.sources.contains_key(path) {
            self.load_now(path)?;
        }
        self.sources.get(path)
    }

    /// Whether a file could not be read.
    pub(crate) fn unreadable(&self, path: &str) -> bool {
        self.unreadable.contains(path)
    }

    fn load_now(&mut self, path: &str) -> Option<()> {
        let text = read_source(&self.root.join(path))?;
        self.keep_source(path, text, None);
        Some(())
    }

    fn keep_source(&mut self, path: &str, text: String, highlight: Option<Highlighted>) {
        if let Some(before) = self.sources.remove(path) {
            self.source_bytes -= source_weight(&before.text);
        }
        let weight = source_weight(&text);
        while self.sources.len() >= SOURCES
            || (self.source_bytes + weight > SOURCE_BYTES && !self.sources.is_empty())
        {
            let Some(oldest) = self.source_order.pop_front() else { break };
            if let Some(gone) = self.sources.remove(&oldest) {
                self.source_bytes -= source_weight(&gone.text);
            }
        }
        self.source_bytes += weight;
        // Secrets that findings point at are shown masked; masking keeps every offset.
        let found = self.model.items.iter().map(|i| &i.finding).filter(|f| f.path == path);
        let text = tx0_diagnostics::mask_secrets(&text, found).unwrap_or(text);
        self.source_order.retain(|p| p != path);
        self.source_order.push_back(path.to_owned());
        let lines = LineIndex::new(&text);
        self.sources.insert(path.to_owned(), Source { text, lines, highlight });
    }

    /// What the worker did with a file: its text when it read it, the length of the text
    /// it highlighted, and the highlighting. A file that changed since it was asked for is
    /// asked for again when it is drawn.
    pub(crate) fn loaded(&mut self, path: &str, text: Option<String>, length: usize, highlight: Highlighted) {
        if !self.highlighting.remove(path) {
            return;
        }
        match text {
            Some(text) if !self.sources.contains_key(path) => self.keep_source(path, text, Some(highlight)),
            None if length == usize::MAX => {
                self.unreadable.insert(path.to_owned());
            }
            _ => {
                if let Some(source) = self.sources.get_mut(path)
                    && source.text.len() == length
                {
                    source.highlight = Some(highlight);
                }
            }
        }
    }

    /// Forgets what is kept of a file that changed.
    fn forget_source(&mut self, path: &str) {
        if let Some(gone) = self.sources.remove(path) {
            self.source_bytes -= source_weight(&gone.text);
        }
        self.highlighting.remove(path);
        self.unreadable.remove(path);
    }

    pub(crate) fn send(&mut self, request: Request) {
        if let Request::Rerun | Request::Tier(_) = request {
            self.status.busy = Some(("checking", Instant::now()));
        }
        if self.requests.send(request).is_err() {
            self.status.failed = Some("the checking thread stopped".into());
        }
    }

    /// The finding the current view is about, if any.
    pub(crate) fn current_item(&self) -> Option<usize> {
        let view = self.view();
        match view.kind {
            Kind::Findings => view.selected_item(),
            Kind::Detail => self.detail_item(),
            _ => None,
        }
    }

    // Navigation.

    pub(crate) fn push(&mut self, mut view: View) {
        view.refresh(&self.model);
        self.stack.push(view);
    }

    /// Back one level; the list below keeps its cursor, on the finding last shown.
    pub(crate) fn pop(&mut self) -> bool {
        if self.stack.len() <= 1 {
            return false;
        }
        let top = self.stack.pop().expect("more than one view");
        if top.kind == Kind::Detail {
            let id = top.detail.id;
            let model = &self.model;
            let view = self.stack.last_mut().expect("the overview is always there");
            view.refresh(model);
            if let Some(at) = view.rows().iter().position(|&i| model.items[i as usize].id == id) {
                view.list.selected = at;
            }
        }
        true
    }

    pub(crate) fn go_to(&mut self, depth: usize) {
        while self.stack.len() > depth + 1 && self.pop() {}
    }

    /// The label of a view in the crumbs.
    pub(crate) fn crumb(&self, view: &View) -> String {
        let scope = &view.scope;
        match view.kind {
            Kind::Overview => "Overview".into(),
            Kind::Settings => "Settings".into(),
            Kind::Detail => {
                let line = self
                    .model
                    .file_range(&view.detail.path)
                    .find(|&i| self.model.items[i].id == view.detail.id)
                    .map(|i| self.line_of(&self.model.items[i].finding))
                    .unwrap_or_default();
                let name = view.detail.path.rsplit('/').next().unwrap_or(&view.detail.path);
                if line == 0 { name.to_owned() } else { format!("{name}:{line}") }
            }
            Kind::Groups(_) | Kind::Findings => {
                let what = if let Some(file) = scope.file {
                    self.model.files.name(file).to_owned()
                } else if let Some(rule) = scope.rule {
                    short_rule(self.model.rules.name(rule)).to_owned()
                } else if let Some(area) = scope.area {
                    area.title().to_owned()
                } else if let Some(language) = scope.language {
                    self.model.label(Key::Language, language)
                } else if let Some(level) = scope.level {
                    super::words::level(level).to_owned()
                } else if let Some(pack) = scope.pack {
                    self.model.label(Key::Pack, u32::from(pack))
                } else if let Some(theme) = scope.theme {
                    self.model.label(Key::Theme, u32::from(theme))
                } else if let Some(depth) = scope.depth {
                    format!("depth {}", depth.as_str())
                } else if let Some(tier) = scope.tier {
                    format!("tier {}", tier.as_str())
                } else if let Some(fresh) = scope.fresh {
                    if fresh { "New" } else { "Known" }.to_owned()
                } else if let Kind::Groups(key) = view.kind {
                    key.plural().to_owned()
                } else {
                    "Findings".to_owned()
                };
                if view.query.is_empty() { what } else { format!("{what} /{}", view.query) }
            }
        }
    }

    /// The line of a finding, counted from 1.
    pub(crate) fn line_of(&self, finding: &Finding) -> u32 {
        self.sources.get(&finding.path).map_or(0, |s| s.lines.position(&s.text, finding.span.start).line + 1)
    }

    pub(crate) fn open_area(&mut self, area: Area) {
        self.go_to(0);
        let scope = Scope { area: Some(area), ..Scope::default() };
        self.push(View::new(Kind::Groups(Key::Rule), scope));
    }

    /// The findings of a theme by pack, as a tile of the overview opens them.
    pub(crate) fn open_theme(&mut self, theme: u8) {
        self.go_to(0);
        // Packs, or the rules of the one pack with findings, or its findings.
        self.drill(Scope { theme: Some(theme), ..Scope::default() });
    }

    /// The findings of packs: a theme by pack, or one pack by rule.
    fn open_packs(&mut self, pattern: &str) -> bool {
        let pattern = pattern.trim().trim_end_matches("/*");
        if let Some(theme) = super::model::theme_index(pattern) {
            self.open_theme(theme);
            return true;
        }
        if tx0_config::packs::pack_named(pattern).is_none() {
            return false;
        }
        self.go_to(0);
        let scope = Scope { pack: Some(super::model::pack_index(pattern)), ..Scope::default() };
        self.push(View::new(Kind::Groups(Key::Rule), scope));
        true
    }

    fn open_groups(&mut self, key: Key) {
        self.go_to(0);
        self.push(View::new(Kind::Groups(key), Scope::default()));
    }

    fn open_all_findings(&mut self) {
        self.go_to(0);
        self.push(View::new(Kind::Findings, Scope::default()));
    }

    pub(crate) fn open_settings(&mut self, section: Option<Section>) {
        if let Some(depth) = self.stack.iter().position(|v| v.kind == Kind::Settings) {
            self.go_to(depth);
        } else {
            let mut view = View::new(Kind::Settings, Scope::default());
            view.settings =
                Some(Box::new(Settings::open(&self.root, self.checker.catalog(), self.flag_tier)));
            self.push(view);
        }
        let catalog = self.checker.catalog();
        if let Some(section) = section
            && let Some(settings) = self.stack.last_mut().and_then(|v| v.settings.as_mut())
        {
            settings.section = Section::ALL.iter().position(|s| *s == section).unwrap_or(0);
            settings.in_sections = false;
            settings.rule = None;
            settings.list = ListState::default();
            settings.rebuild(catalog);
        }
    }

    /// Goes from a scope down to the next level: grouped by rule, then by file, then the
    /// findings. Levels with a single row are passed through.
    pub(crate) fn drill(&mut self, mut scope: Scope) {
        while let Some(key) = scope.next_key() {
            let groups = self.model.groups(&scope, key);
            if groups.len() == 1 {
                scope = scope.with(key, groups[0].value);
                continue;
            }
            self.push(View::new(Kind::Groups(key), scope));
            return;
        }
        self.push(View::new(Kind::Findings, scope));
    }

    pub(crate) fn open_detail(&mut self, index: usize) {
        let Some(item) = self.model.items.get(index) else { return };
        let mut view = View::new(Kind::Detail, self.view().scope.clone());
        view.detail.id.clone_from(&item.id);
        view.detail.path.clone_from(&item.finding.path);
        self.push(view);
    }

    /// Enter on the current view.
    pub(crate) fn open(&mut self) {
        let model = &self.model;
        let view = self.view();
        match view.kind {
            Kind::Overview => match view.overview.pane {
                OverviewPane::Areas => self.open_theme(view.overview.area.min(THEME_COUNT - 1) as u8),
                OverviewPane::Rules => {
                    if let Some(group) = model.stats.top_rules.get(view.overview.rules.selected) {
                        let scope = Scope { rule: Some(group.value), ..Scope::default() };
                        self.drill(scope);
                    }
                }
                OverviewPane::Files => {
                    if let Some(group) = model.stats.top_files.get(view.overview.files.selected) {
                        let scope = Scope { file: Some(group.value), ..Scope::default() };
                        self.push(View::new(Kind::Findings, scope));
                    }
                }
            },
            Kind::Groups(key) => {
                if let Some(group) = view.selected_group() {
                    let scope = view.scope.with(key, group.value);
                    if key == Key::File {
                        self.push(View::new(Kind::Findings, scope));
                    } else {
                        self.drill(scope);
                    }
                }
            }
            Kind::Findings => {
                if let Some(index) = view.selected_item() {
                    self.open_detail(index);
                }
            }
            Kind::Detail | Kind::Settings => {}
        }
    }

    /// The findings of the file of the detail view that pass the filters, in order.
    pub(crate) fn file_items(&self, path: &str) -> Vec<usize> {
        self.model.file_range(path).filter(|&i| self.model.filters.admits(&self.model.facts[i])).collect()
    }

    /// The finding the detail view shows: by id, or the one nearest to where it was.
    pub(crate) fn detail_item(&self) -> Option<usize> {
        let view = self.view();
        let items = &self.model.items;
        // The finding is looked for in its file first, which is a short range.
        self.model
            .file_range(&view.detail.path)
            .find(|&i| items[i].id == view.detail.id)
            .or_else(|| self.model.index_of_id(&view.detail.id))
            .or_else(|| self.file_items(&view.detail.path).first().copied())
    }

    /// Moves to the next or previous finding in the file of the detail view, or in the list.
    fn step(&mut self, forward: bool) {
        match self.view().kind {
            Kind::Detail => {
                let path = self.view().detail.path.clone();
                let items = self.file_items(&path);
                let Some(current) = self.detail_item() else { return };
                let at = items.iter().position(|&i| i == current).unwrap_or(0);
                let next = if forward {
                    (at + 1) % items.len().max(1)
                } else {
                    (at + items.len() - 1) % items.len().max(1)
                };
                if let Some(&index) = items.get(next) {
                    if items.len() > 1 && ((forward && next == 0) || (!forward && next + 1 == items.len())) {
                        self.note("Back at the other end of the file's findings.");
                    }
                    let id = self.model.items[index].id.clone();
                    let detail = &mut self.view_mut().detail;
                    detail.id = id;
                    detail.scroll = None;
                }
            }
            Kind::Findings | Kind::Groups(_) => self.move_by(if forward { 1 } else { -1 }),
            _ => {}
        }
    }

    // Keys.

    #[allow(clippy::too_many_lines)]
    pub(crate) fn key(&mut self, key: KeyEvent) -> Effect {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return Effect::None;
        }
        match &mut self.mode {
            Mode::Normal => self.normal_key(key),
            Mode::Welcome => {
                self.dismiss_welcome();
                // The keys that answer the popup do nothing else; any other key goes on.
                if matches!(key.code, KeyCode::Enter | KeyCode::Esc | KeyCode::Char(' ')) {
                    Effect::None
                } else {
                    self.normal_key(key)
                }
            }
            Mode::Filter(line) => {
                let edited = line.handle(key);
                let text = line.text.clone();
                match edited {
                    Edited::Changed => self.set_query(&text),
                    Edited::Submit => {
                        self.mode = Mode::Normal;
                        if !text.trim().is_empty() {
                            let n = self.view().len();
                            self.note(format!("Filtered to {n} rows. Esc clears the filter."));
                        }
                    }
                    Edited::Cancel => {
                        self.mode = Mode::Normal;
                        self.set_query("");
                    }
                    Edited::Ignored => match key.code {
                        KeyCode::Down => self.move_by(1),
                        KeyCode::Up => self.move_by(-1),
                        _ => {}
                    },
                    Edited::Moved => {}
                }
                Effect::None
            }
            Mode::Command(prompt) => {
                match key.code {
                    KeyCode::Tab => {
                        if prompt.accept() {
                            prompt.complete(&self.model, &self.catalog_rules);
                        } else {
                            prompt.move_selection(1);
                        }
                        return Effect::None;
                    }
                    KeyCode::BackTab | KeyCode::Up => {
                        prompt.move_selection(-1);
                        return Effect::None;
                    }
                    KeyCode::Down => {
                        prompt.move_selection(1);
                        return Effect::None;
                    }
                    _ => {}
                }
                match prompt.line.handle(key) {
                    Edited::Changed => prompt.complete(&self.model, &self.catalog_rules),
                    Edited::Submit => {
                        let mut prompt = prompt.clone();
                        if prompt.selected.is_some() {
                            prompt.accept();
                        }
                        self.mode = Mode::Normal;
                        return self.command(prompt.line.text.trim());
                    }
                    Edited::Cancel => self.mode = Mode::Normal,
                    _ => {}
                }
                Effect::None
            }
            Mode::Prefix(prefix) => {
                let prefix = *prefix;
                self.mode = Mode::Normal;
                if key.code == KeyCode::Esc {
                    return Effect::None;
                }
                if let KeyCode::Char(c) = key.code {
                    return self.prefixed(prefix, c);
                }
                Effect::None
            }
            Mode::Help(scroll) => {
                match key.code {
                    KeyCode::Char('j') | KeyCode::Down => *scroll += 1,
                    KeyCode::Char('k') | KeyCode::Up => *scroll = scroll.saturating_sub(1),
                    KeyCode::PageDown | KeyCode::Char(' ') => *scroll += 10,
                    KeyCode::PageUp => *scroll = scroll.saturating_sub(10),
                    _ => self.mode = Mode::Normal,
                }
                Effect::None
            }
            Mode::Reason(line) => {
                match line.handle(key) {
                    Edited::Submit => {
                        let reason = line.text.trim().to_owned();
                        if reason.is_empty() {
                            // The dialog stays open: what is typed next is still the reason,
                            // not a command.
                            self.note("A suppression needs a reason, so others know why. Esc cancels.");
                            return Effect::None;
                        }
                        self.mode = Mode::Normal;
                        if let Some(index) = self.current_item() {
                            let item = &self.model.items[index];
                            let (id, path) = (item.id.clone(), item.finding.path.clone());
                            self.send(Request::Suppress { id, path, reason });
                        }
                    }
                    Edited::Cancel => {
                        self.mode = Mode::Normal;
                        self.note("Not suppressed.");
                    }
                    _ => {}
                }
                Effect::None
            }
            Mode::Confirm(_) => {
                let Mode::Confirm(confirm) = std::mem::replace(&mut self.mode, Mode::Normal) else {
                    unreachable!()
                };
                // Only Enter confirms, as the dialog says: `y` is also "copy id".
                if key.code == KeyCode::Enter {
                    self.confirmed(confirm);
                } else {
                    self.note(match confirm {
                        Confirm::Fix { .. } => "Not fixed; the file is unchanged.",
                        Confirm::Config { .. } => "Not changed; tx0.toml is as it was.",
                    });
                }
                Effect::None
            }
            Mode::Menu(menu) => {
                let len = menu.entries.len();
                match key.code {
                    KeyCode::Char('j') | KeyCode::Down => {
                        menu.selected = (menu.selected + 1).min(len.saturating_sub(1));
                    }
                    KeyCode::Char('k') | KeyCode::Up => menu.selected = menu.selected.saturating_sub(1),
                    KeyCode::Esc | KeyCode::Char('q') => self.mode = Mode::Normal,
                    KeyCode::Enter => {
                        let action = menu.entries.get(menu.selected).map(|e| e.action.clone());
                        self.mode = Mode::Normal;
                        if let Some(action) = action {
                            return self.menu_action(action);
                        }
                    }
                    KeyCode::Char(c) => {
                        let action = menu.entries.iter().find(|e| e.key == c).map(|e| e.action.clone());
                        if let Some(action) = action {
                            self.mode = Mode::Normal;
                            return self.menu_action(action);
                        }
                    }
                    _ => {}
                }
                Effect::None
            }
            Mode::Edit { line, edit, label } => {
                match line.handle(key) {
                    Edited::Submit => {
                        let (typed, edit, label) = (line.text.clone(), edit.clone(), label.clone());
                        self.mode = Mode::Normal;
                        match settings::parse_typed(&edit, &typed) {
                            Ok(value) => self.change_setting(&edit, value.as_ref(), &label),
                            Err(error) => self.note(format!("Not changed: {error}.")),
                        }
                    }
                    Edited::Cancel => self.mode = Mode::Normal,
                    _ => {}
                }
                Effect::None
            }
        }
    }

    pub(crate) fn set_query(&mut self, query: &str) {
        if self.view().kind == Kind::Settings {
            let catalog = self.checker.catalog();
            if let Some(settings) = self.stack.last_mut().and_then(|v| v.settings.as_mut()) {
                query.clone_into(&mut settings.query);
                settings.list = ListState::default();
                settings.rebuild(catalog);
            }
            return;
        }
        let model = &self.model;
        let view = self.stack.last_mut().expect("the overview is always there");
        view.refresh(model);
        view.set_query(query, model);
    }

    pub(crate) fn dismiss_welcome(&mut self) {
        if matches!(self.mode, Mode::Welcome) {
            self.mode = Mode::Normal;
        }
        if let Some(file) = self.hint_file.take() {
            if let Some(dir) = file.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(file, "The first-run popup of tx0 ui was read.\n");
        }
    }

    /// The height of the list in rows, for paging.
    fn page(&self) -> isize {
        let height = if self.hits.list.height > 0 { self.hits.list.height } else { self.hits.rows.height };
        isize::try_from(height.max(2) / 2).unwrap_or(1)
    }

    #[allow(clippy::too_many_lines)]
    fn normal_key(&mut self, key: KeyEvent) -> Effect {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let kind = self.view().kind;
        // Keys that do the same everywhere.
        match key.code {
            KeyCode::Char('q') => {
                self.quit = true;
                return Effect::None;
            }
            KeyCode::Char('?') => {
                self.mode = Mode::Help(0);
                return Effect::None;
            }
            KeyCode::Char(':') => {
                let mut prompt = Prompt::default();
                prompt.complete(&self.model, &self.catalog_rules);
                self.mode = Mode::Command(prompt);
                return Effect::None;
            }
            KeyCode::Char('p') if ctrl => {
                let mut prompt = Prompt::default();
                prompt.complete(&self.model, &self.catalog_rules);
                self.mode = Mode::Command(prompt);
                return Effect::None;
            }
            KeyCode::Char('/') => {
                let query = match &self.view().settings {
                    Some(s) => s.query.clone(),
                    None => self.view().query.clone(),
                };
                if kind != Kind::Overview && kind != Kind::Detail {
                    if let Some(settings) = self.stack.last_mut().and_then(|v| v.settings.as_mut()) {
                        settings.section =
                            Section::ALL.iter().position(|s| *s == Section::Rules).unwrap_or(0);
                        settings.rule = None;
                        settings.in_sections = false;
                    }
                    self.mode = Mode::Filter(Line::new(&query));
                } else {
                    self.note("The filter works on lists; open one with Enter, or :findings for all.");
                }
                return Effect::None;
            }
            KeyCode::Char('g') if !ctrl => {
                self.mode = Mode::Prefix('g');
                return Effect::None;
            }
            KeyCode::Char(',') => {
                self.open_settings(None);
                return Effect::None;
            }
            KeyCode::Char('r') if kind != Kind::Settings => {
                self.send(Request::Rerun);
                return Effect::None;
            }
            KeyCode::Char('t') if kind != Kind::Settings => {
                let i = Tier::ALL.iter().position(|t| *t == self.tier).unwrap_or(0);
                self.set_tier(Tier::ALL[(i + 1) % Tier::ALL.len()]);
                return Effect::None;
            }
            KeyCode::Char('L') => {
                let next = match self.model.filters.level {
                    None => Some(Severity::Warning),
                    Some(Severity::Warning) => Some(Severity::Error),
                    Some(_) => None,
                };
                self.set_level(next);
                return Effect::None;
            }
            KeyCode::Char('d') if !ctrl && kind != Kind::Settings => {
                self.toggle_new();
                return Effect::None;
            }
            KeyCode::Char('F') => {
                self.toggle_fixable();
                return Effect::None;
            }
            KeyCode::Char('x') if kind != Kind::Settings => {
                self.clear_filters();
                return Effect::None;
            }
            KeyCode::Char('<') => {
                self.split = self.split.saturating_sub(4).max(20);
                return Effect::None;
            }
            KeyCode::Char('>') => {
                self.split = (self.split + 4).min(80);
                return Effect::None;
            }
            KeyCode::Esc | KeyCode::Backspace => {
                self.back();
                return Effect::None;
            }
            _ => {}
        }
        match kind {
            Kind::Overview => self.overview_key(key),
            Kind::Groups(_) | Kind::Findings => self.list_key(key),
            Kind::Detail => self.detail_key(key),
            Kind::Settings => self.settings_key(key),
        }
    }

    /// Esc: the filter first, then the preview's focus, then back one level.
    fn back(&mut self) {
        let view = self.view();
        if view.kind == Kind::Settings {
            let catalog = self.checker.catalog();
            if let Some(settings) = self.stack.last_mut().and_then(|v| v.settings.as_mut()) {
                if settings.rule.is_some() {
                    settings.rule = None;
                    settings.rebuild(catalog);
                    return;
                }
                if !settings.query.is_empty() {
                    settings.query.clear();
                    settings.rebuild(catalog);
                    return;
                }
                if !settings.in_sections {
                    settings.in_sections = true;
                    return;
                }
            }
        } else if !view.query.is_empty() {
            self.set_query("");
            return;
        } else if view.preview_focus {
            self.view_mut().preview_focus = false;
            return;
        }
        if !self.pop() && self.model.filters.active() {
            self.clear_filters();
        }
    }

    fn move_by(&mut self, delta: isize) {
        let view = self.view_mut();
        let len = view.len();
        view.list.move_by(delta, len);
        view.preview_scroll = 0;
    }

    fn movement(key: KeyEvent, page: isize) -> Option<isize> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        Some(match key.code {
            KeyCode::Char('j') | KeyCode::Down => 1,
            KeyCode::Char('k') | KeyCode::Up => -1,
            KeyCode::Char('d') if ctrl => page,
            KeyCode::Char('u') if ctrl => -page,
            KeyCode::PageDown => page * 2,
            KeyCode::PageUp => -page * 2,
            KeyCode::Home => isize::MIN / 2,
            KeyCode::End | KeyCode::Char('G') => isize::MAX / 2,
            _ => return None,
        })
    }

    fn overview_key(&mut self, key: KeyEvent) -> Effect {
        let page = self.page();
        let rules = self.model.stats.top_rules.len();
        let files = self.model.stats.top_files.len();
        let overview = &mut self.view_mut().overview;
        match key.code {
            KeyCode::Tab => {
                overview.pane = match overview.pane {
                    OverviewPane::Areas => OverviewPane::Rules,
                    OverviewPane::Rules => OverviewPane::Files,
                    OverviewPane::Files => OverviewPane::Areas,
                };
            }
            KeyCode::BackTab => {
                overview.pane = match overview.pane {
                    OverviewPane::Areas => OverviewPane::Files,
                    OverviewPane::Rules => OverviewPane::Areas,
                    OverviewPane::Files => OverviewPane::Rules,
                };
            }
            KeyCode::Char(c @ '1'..='9') if (c as usize) - ('1' as usize) < THEME_COUNT => {
                self.open_theme(((c as usize) - ('1' as usize)) as u8);
            }
            KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right if overview.pane != OverviewPane::Areas => {
                self.open();
            }
            KeyCode::Enter => self.open(),
            KeyCode::Char('l') | KeyCode::Right => overview.area = (overview.area + 1).min(THEME_COUNT - 1),
            KeyCode::Char('h') | KeyCode::Left => {
                if overview.pane == OverviewPane::Areas {
                    overview.area = overview.area.saturating_sub(1);
                } else {
                    overview.pane = OverviewPane::Areas;
                }
            }
            KeyCode::Char('j') | KeyCode::Down if overview.pane == OverviewPane::Areas => {
                overview.pane = OverviewPane::Rules;
            }
            _ => {
                if let Some(delta) = Self::movement(key, page) {
                    match overview.pane {
                        OverviewPane::Areas => {}
                        OverviewPane::Rules => {
                            if delta < 0 && overview.rules.selected == 0 {
                                overview.pane = OverviewPane::Areas;
                            } else {
                                overview.rules.move_by(delta, rules);
                            }
                        }
                        OverviewPane::Files => {
                            if delta < 0 && overview.files.selected == 0 {
                                overview.pane = OverviewPane::Areas;
                            } else {
                                overview.files.move_by(delta, files);
                            }
                        }
                    }
                } else {
                    return self.finding_key(key);
                }
            }
        }
        Effect::None
    }

    fn list_key(&mut self, key: KeyEvent) -> Effect {
        let page = self.page();
        let kind = self.view().kind;
        if self.view().preview_focus {
            match key.code {
                KeyCode::Char('j') | KeyCode::Down => self.view_mut().preview_scroll += 1,
                KeyCode::Char('k') | KeyCode::Up => {
                    let view = self.view_mut();
                    view.preview_scroll = view.preview_scroll.saturating_sub(1);
                }
                KeyCode::Tab | KeyCode::Char('h') | KeyCode::Left => self.view_mut().preview_focus = false,
                KeyCode::Enter => self.open(),
                _ => return self.finding_key(key),
            }
            return Effect::None;
        }
        if let Some(delta) = Self::movement(key, page) {
            self.move_by(delta);
            return Effect::None;
        }
        match key.code {
            KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => self.open(),
            KeyCode::Char('h') | KeyCode::Left => self.back(),
            KeyCode::Tab if kind == Kind::Findings => self.view_mut().preview_focus = true,
            KeyCode::Char('n' | ']') => self.step(true),
            KeyCode::Char('N' | '[') => self.step(false),
            KeyCode::Char('o') => {
                if let Kind::Groups(key) = kind {
                    let mut next = key.next();
                    while self.view().scope.fixes(next) && next != key {
                        next = next.next();
                    }
                    self.regroup(next);
                } else {
                    self.note("o groups lists of rules and files; this is a list of findings.");
                }
            }
            _ => return self.finding_key(key),
        }
        Effect::None
    }

    fn regroup(&mut self, key: Key) {
        let model = &self.model;
        let view = self.stack.last_mut().expect("the overview is always there");
        let selected = view.current_anchor(model);
        view.kind = Kind::Groups(key);
        view.built = None;
        view.list = ListState::default();
        view.anchor = if matches!(selected, Anchor::Group(_)) { Anchor::None } else { selected };
        view.refresh(model);
        self.note(format!("Grouped by {}. o groups by {} next.", key.noun(), key.next().noun()));
    }

    fn detail_key(&mut self, key: KeyEvent) -> Effect {
        let page = self.page();
        match key.code {
            KeyCode::Char('n' | ']' | 'J') => self.step(true),
            KeyCode::Char('N' | '[' | 'K') => self.step(false),
            KeyCode::Char('h') | KeyCode::Left => self.back(),
            _ => {
                if let Some(delta) = Self::movement(key, page) {
                    let height = usize::from(self.hits.code.height);
                    let detail = &mut self.view_mut().detail;
                    let current = detail.scroll.unwrap_or(0);
                    detail.scroll = Some(current.saturating_add_signed(delta).min(usize::MAX / 4));
                    let _ = height;
                } else {
                    return self.finding_key(key);
                }
            }
        }
        Effect::None
    }

    /// Keys that act on the finding in view.
    fn finding_key(&mut self, key: KeyEvent) -> Effect {
        let action = match key.code {
            KeyCode::Char('f') => MenuAction::Fix,
            KeyCode::Char('s') => MenuAction::Suppress,
            KeyCode::Char('e') => MenuAction::Editor,
            KeyCode::Char('y') => MenuAction::Copy,
            KeyCode::Char('a' | '.') => {
                self.actions_menu();
                return Effect::None;
            }
            _ => return Effect::None,
        };
        if self.current_item().is_none() {
            if matches!(key.code, KeyCode::Char('f' | 's' | 'e' | 'y')) {
                self.note("Pick a finding first: open a list with Enter.");
            }
            return Effect::None;
        }
        self.menu_action(action)
    }

    #[allow(clippy::too_many_lines)]
    fn actions_menu(&mut self) {
        let Some(index) = self.current_item() else {
            self.note("Pick a finding first: open a list with Enter.");
            return;
        };
        let item = &self.model.items[index];
        let rule = item.finding.rule.clone();
        let path = item.finding.path.clone();
        let mut entries = Vec::new();
        let mut add =
            |key: char, label: String, action: MenuAction| entries.push(MenuEntry { key, label, action });
        match item.fix() {
            Some(Applicability::Safe) => add('f', "Apply the fix (safe)".into(), MenuAction::Fix),
            Some(Applicability::Unsafe) => {
                add('f', "Apply the fix (asks first: may change behaviour)".into(), MenuAction::Fix);
            }
            _ => {}
        }
        add('s', "Suppress here, with a reason".into(), MenuAction::Suppress);
        add('e', "Open in $EDITOR at the line".into(), MenuAction::Editor);
        add('y', "Copy the finding's id".into(), MenuAction::Copy);
        let known = self.checker.catalog().rule(&rule).is_some();
        if known {
            let short = short_rule(&rule).to_owned();
            add(
                'o',
                format!("Turn {short} off in {path}"),
                MenuAction::RuleOff(RuleScope::Paths(vec![path.clone()])),
            );
            if let Some((dir, _)) = path.rsplit_once('/') {
                add(
                    'd',
                    format!("Turn {short} off in {dir}/"),
                    MenuAction::RuleOff(RuleScope::Paths(vec![format!("{dir}/**")])),
                );
            }
            add('p', format!("Turn {short} off for the project"), MenuAction::RuleOff(RuleScope::Project));
            match item.finding.severity {
                Severity::Error => {
                    add(
                        'w',
                        "Lower its level to warning, for the project".into(),
                        MenuAction::Level(Level::Warning),
                    );
                    add(
                        'n',
                        "Lower its level to note, for the project".into(),
                        MenuAction::Level(Level::Note),
                    );
                }
                Severity::Warning => {
                    add(
                        'n',
                        "Lower its level to note, for the project".into(),
                        MenuAction::Level(Level::Note),
                    );
                }
                Severity::Note => {}
            }
            add('i', "Show the rule in the settings".into(), MenuAction::ShowRule);
        }
        let title = format!("{} {}", short_rule(&rule), self.theme.sym.dot);
        self.mode = Mode::Menu(Menu { title: format!("{title} actions"), entries, selected: 0 });
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn menu_action(&mut self, action: MenuAction) -> Effect {
        if let MenuAction::Choose(edit, value) = &action {
            let value = Value::from(value.as_str());
            let label = match edit {
                Edit::Choice { key, .. } => key.clone(),
                Edit::Level { rule, .. } => short_rule(rule).to_owned(),
                Edit::PackField { pattern, .. } | Edit::Pack { pattern } => pattern.clone(),
                _ => String::new(),
            };
            let edit = edit.clone();
            self.change_setting(&edit, Some(&value), &label);
            return Effect::None;
        }
        let Some(index) = self.current_item() else { return Effect::None };
        let item = &self.model.items[index];
        let (id, path, rule) = (item.id.clone(), item.finding.path.clone(), item.finding.rule.clone());
        match action {
            MenuAction::Fix => self.fix(index),
            MenuAction::Suppress => self.mode = Mode::Reason(Line::default()),
            MenuAction::Editor => {
                let start = item.finding.span.start;
                let (line, column) = self.source_now(&path).map_or((1, 1), |s| {
                    let p = s.lines.position(&s.text, start);
                    (p.line + 1, p.column_utf8 + 1)
                });
                return Effect::Edit(path, line, column);
            }
            MenuAction::Copy => return Effect::Copy(id),
            MenuAction::RuleOff(scope) => {
                let what = match &scope {
                    RuleScope::Project => format!("turn {} off for the project", short_rule(&rule)),
                    RuleScope::Paths(paths) => {
                        format!("turn {} off in {}", short_rule(&rule), paths.join(", "))
                    }
                };
                let edit = Edit::Level { rule, scope };
                let value = Value::from("off");
                let result = settings::apply(&self.config_text(), &edit, Some(&value));
                self.propose(what, result);
            }
            MenuAction::Level(level) => {
                let what = format!("set {} to {} for the project", short_rule(&rule), level.as_str());
                let edit = Edit::Level { rule, scope: RuleScope::Project };
                let value = Value::from(level.as_str());
                let result = settings::apply(&self.config_text(), &edit, Some(&value));
                self.propose(what, result);
            }
            MenuAction::ShowRule => {
                self.open_settings(Some(Section::Rules));
                let catalog = self.checker.catalog();
                if let Some(settings) = self.stack.last_mut().and_then(|v| v.settings.as_mut()) {
                    settings.rule = Some(rule);
                    settings.list = ListState::default();
                    settings.rebuild(catalog);
                }
            }
            MenuAction::Choose(..) => {}
        }
        Effect::None
    }

    fn fix(&mut self, index: usize) {
        let item = &self.model.items[index];
        let (id, path) = (item.id.clone(), item.finding.path.clone());
        match item.fix() {
            None => self.note("This finding has no automatic fix. Change the code, or suppress it with s."),
            Some(Applicability::Suggestion) => {
                self.note(
                    "The fix is a suggestion to finish by hand; the code view shows it. e opens the editor.",
                );
            }
            Some(Applicability::Safe) => self.send(Request::Fix { id, path, unsafe_too: false }),
            Some(Applicability::Unsafe) => {
                let finding = item.finding.clone();
                let diff = self
                    .source_now(&path)
                    .map(|s| super::draw::fix_diff(&finding, &s.text))
                    .unwrap_or_default();
                self.mode = Mode::Confirm(Confirm::Fix { id, path, diff });
            }
        }
    }

    fn confirmed(&mut self, confirm: Confirm) {
        match confirm {
            Confirm::Fix { id, path, .. } => self.send(Request::Fix { id, path, unsafe_too: true }),
            Confirm::Config { text, what, .. } => {
                let file = self.root.join(CONFIG_FILE);
                match std::fs::write(&file, &text) {
                    Ok(()) => {
                        self.note(format!("Wrote tx0.toml: {what}. Checking again."));
                        self.status.busy = Some(("checking", Instant::now()));
                        self.send(Request::Changed {
                            paths: vec![CONFIG_FILE.to_owned()],
                            structural: false,
                        });
                        self.reload_settings();
                    }
                    Err(error) => self.note(format!("Cannot write tx0.toml: {error}")),
                }
            }
        }
    }

    /// The text of `tx0.toml` now, empty when there is none.
    pub(crate) fn config_text(&self) -> String {
        std::fs::read_to_string(self.root.join(CONFIG_FILE)).unwrap_or_default()
    }

    /// Shows a change of `tx0.toml` as a diff and asks before writing it.
    pub(crate) fn propose(&mut self, what: String, result: Result<String, String>) {
        let before = self.config_text();
        let text = match result {
            Ok(text) => text,
            Err(error) => {
                self.note(format!("Not changed: {error}"));
                return;
            }
        };
        if text == before {
            self.note(format!("Nothing to change: tx0.toml already does that ({what})."));
            return;
        }
        if let Err(error) = settings::validate(&text, self.checker.catalog()) {
            self.note(format!("Not changed: tx0.toml would not read: {error}"));
            return;
        }
        let diff = tx0_config::edit::diff(&before, &text, 2);
        self.mode = Mode::Confirm(Confirm::Config { text, diff, what });
    }

    fn change_setting(&mut self, edit: &Edit, value: Option<&Value>, label: &str) {
        let what = match value {
            Some(v) => format!("{label} = {v}"),
            None => format!("{label} back to its default"),
        };
        let result = settings::apply(&self.config_text(), edit, value);
        self.propose(what, result);
    }

    fn set_tier(&mut self, tier: Tier) {
        self.tier = tier;
        self.flag_tier = Some(tier);
        self.send(Request::Tier(tier));
        self.note(format!(
            "Checking with tier {} for this session; :settings writes it to tx0.toml.",
            tier.as_str()
        ));
    }

    fn set_level(&mut self, level: Option<Severity>) {
        self.model.filters.level = level;
        self.model.changed();
        self.note(match level {
            Some(Severity::Error) => "Showing errors only. L shows all again.",
            Some(Severity::Warning) => "Showing warnings and errors. L again: errors only.",
            None | Some(Severity::Note) => "Showing all levels.",
        });
    }

    fn toggle_new(&mut self) {
        self.model.filters.only_new = !self.model.filters.only_new;
        self.model.changed();
        self.note(if self.model.filters.only_new {
            "Showing only new findings: not in the baseline or the last recorded check."
        } else {
            "Showing all findings, new and known."
        });
    }

    fn toggle_fixable(&mut self) {
        self.model.filters.only_fixable = !self.model.filters.only_fixable;
        self.model.changed();
        self.note(if self.model.filters.only_fixable {
            "Showing only findings with an automatic fix."
        } else {
            "Showing all findings, with a fix or without."
        });
    }

    fn clear_filters(&mut self) {
        let had = self.model.filters.active() || !self.view().query.is_empty();
        self.model.filters = super::model::Filters::default();
        self.model.changed();
        if !self.view().query.is_empty() {
            self.set_query("");
        }
        if had {
            self.note("Showing all findings: the filters are cleared.");
        }
    }

    fn prefixed(&mut self, prefix: char, c: char) -> Effect {
        if prefix != 'g' {
            return Effect::None;
        }
        match c {
            'g' => {
                let kind = self.view().kind;
                match kind {
                    Kind::Detail => self.view_mut().detail.scroll = Some(0),
                    Kind::Overview => {
                        let overview = &mut self.view_mut().overview;
                        overview.rules.selected = 0;
                        overview.files.selected = 0;
                    }
                    Kind::Settings => {
                        if let Some(s) = self.stack.last_mut().and_then(|v| v.settings.as_mut()) {
                            s.list.selected = 0;
                        }
                    }
                    _ => self.move_by(isize::MIN / 2),
                }
            }
            'e' => self.move_by(isize::MAX / 2),
            'o' => self.go_to(0),
            's' => self.open_area(Area::Security),
            'r' => self.open_area(Area::Reliability),
            'm' => self.open_area(Area::Maintainability),
            'p' => self.open_area(Area::Performance),
            'u' => self.open_groups(Key::Rule),
            'f' => self.open_groups(Key::File),
            'l' => self.open_all_findings(),
            'n' => self.toggle_new(),
            'x' => self.toggle_fixable(),
            'c' => self.open_settings(None),
            _ => self.note(format!("g {c} goes nowhere; g shows where it can go.")),
        }
        Effect::None
    }

    /// The entries of the `g` popup: key and where it goes.
    pub(crate) fn prefix_entries() -> &'static [(char, &'static str)] {
        &[
            ('g', "first row"),
            ('e', "last row"),
            ('o', "overview"),
            ('s', "security"),
            ('r', "reliability"),
            ('m', "maintainability"),
            ('p', "performance"),
            ('u', "all rules"),
            ('f', "all files"),
            ('l', "all findings"),
            ('n', "new only, or all"),
            ('x', "fixable only, or all"),
            ('c', "settings"),
        ]
    }

    /// Runs a command typed after `:`.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn command(&mut self, text: &str) -> Effect {
        let (name, argument) = text.split_once(' ').map_or((text, ""), |(n, a)| (n, a.trim()));
        if name.is_empty() {
            return Effect::None;
        }
        let Some(command) = command::find(name) else {
            self.note(format!("No command :{name}. : shows them all."));
            return Effect::None;
        };
        if command.argument != Argument::None && command.argument != Argument::Section && argument.is_empty()
        {
            self.note(format!(
                ":{} needs {}.",
                command.name,
                match command.argument {
                    Argument::Rule => "a rule, such as :rule go:self-assignment",
                    Argument::File => "a path, such as :file src/main.go",
                    Argument::Tier => "a tier: default, recommended, strict or all",
                    Argument::Level => "a level: all, warning or error",
                    Argument::Group => "what to group by: rule, file, area, language, level, tier or new",
                    _ => "an argument",
                }
            ));
            return Effect::None;
        }
        match command.name {
            "overview" => self.go_to(0),
            "security" => self.open_area(Area::Security),
            "reliability" => self.open_area(Area::Reliability),
            "maintainability" => self.open_area(Area::Maintainability),
            "performance" => self.open_area(Area::Performance),
            "rules" => self.open_groups(Key::Rule),
            "packs" => self.open_groups(Key::Pack),
            "themes" => self.open_groups(Key::Theme),
            "files" => self.open_groups(Key::File),
            "findings" => self.open_all_findings(),
            "rule" => {
                let id = self.rule_named(argument);
                match self.model.rules.get(&id) {
                    Some(rule) => {
                        self.go_to(0);
                        self.drill(Scope { rule: Some(rule), ..Scope::default() });
                    }
                    None if self.checker.catalog().rule(&id).is_some() => {
                        self.note(format!("{argument} found nothing here; the settings show it."));
                        self.open_settings(Some(Section::Rules));
                        let catalog = self.checker.catalog();
                        if let Some(s) = self.stack.last_mut().and_then(|v| v.settings.as_mut()) {
                            s.rule = Some(id);
                            s.rebuild(catalog);
                        }
                    }
                    None => self.note(format!("No rule {argument}.")),
                }
            }
            "file" => match self.model.files.get(argument) {
                Some(file) => {
                    self.go_to(0);
                    self.push(View::new(Kind::Findings, Scope { file: Some(file), ..Scope::default() }));
                }
                None => self.note(format!("No findings in {argument}.")),
            },
            "new" => self.toggle_new(),
            "fixable" => self.toggle_fixable(),
            "pack" => {
                if !self.open_packs(argument) {
                    self.note(format!(
                        "No pack {argument}: a theme such as security, or a pack such as security/injection."
                    ));
                }
            }
            "depth" => match tx0_config::Depth::parse(argument) {
                Some(depth) => {
                    self.go_to(0);
                    let scope = Scope { depth: Some(depth), ..Scope::default() };
                    self.push(View::new(Kind::Groups(Key::Rule), scope));
                }
                None => self.note(format!("No depth {argument}: fast, project or deep.")),
            },
            "level" => match argument {
                "all" | "note" | "notes" => self.set_level(None),
                "warning" | "warnings" => self.set_level(Some(Severity::Warning)),
                "error" | "errors" => self.set_level(Some(Severity::Error)),
                other => self.note(format!("No level {other}: all, warning or error.")),
            },
            "group" => match Key::parse(argument) {
                Some(key) => {
                    if matches!(self.view().kind, Kind::Groups(_)) {
                        self.regroup(key);
                    } else {
                        self.open_groups(key);
                    }
                }
                None => self.note(format!("Cannot group by {argument}.")),
            },
            "tier" => match Tier::parse(argument) {
                Some(tier) => self.set_tier(tier),
                None => self.note(format!("No tier {argument}: default, recommended, strict or all.")),
            },
            "clear" => self.clear_filters(),
            "settings" => {
                let section = Section::ALL.iter().copied().find(|s| s.title().eq_ignore_ascii_case(argument));
                self.open_settings(section);
            }
            "recheck" => self.send(Request::Rerun),
            "help" => self.mode = Mode::Help(0),
            "quit" => self.quit = true,
            _ => {}
        }
        Effect::None
    }

    /// The rule a name given to `:rule` means: a full id, an id without `tx0/`, or a name
    /// without its language, such as `is-literal`, preferring rules that found something.
    fn rule_named(&self, name: &str) -> String {
        let full = if name.contains('/') { name.to_owned() } else { format!("tx0/{name}") };
        if self.model.rules.get(&full).is_some() || self.checker.catalog().rule(&full).is_some() {
            return full;
        }
        let suffix = format!(":{}", name.rsplit(':').next().unwrap_or(name));
        let found = (0..self.model.rules.len() as u32)
            .map(|i| self.model.rules.name(i))
            .find(|r| r.ends_with(&suffix));
        let known = || self.catalog_rules.iter().map(String::as_str).find(|r| r.ends_with(&suffix));
        found.or_else(known).map_or(full, str::to_owned)
    }

    fn settings_key(&mut self, key: KeyEvent) -> Effect {
        let page = self.page();
        let catalog = self.checker.catalog();
        let Some(settings) = self.stack.last_mut().and_then(|v| v.settings.as_mut()) else {
            return Effect::None;
        };
        if settings.in_sections {
            match key.code {
                KeyCode::Char('j') | KeyCode::Down => {
                    settings.section = (settings.section + 1).min(Section::ALL.len() - 1);
                    settings.rule = None;
                    settings.list = ListState::default();
                    settings.rebuild(catalog);
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    settings.section = settings.section.saturating_sub(1);
                    settings.rule = None;
                    settings.list = ListState::default();
                    settings.rebuild(catalog);
                }
                KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right | KeyCode::Tab => {
                    settings.in_sections = false;
                }
                KeyCode::Char('h') | KeyCode::Left => self.back(),
                _ => {}
            }
            return Effect::None;
        }
        let len = settings.rows.len();
        if let Some(delta) = Self::movement(key, page) {
            settings.list.move_by(delta, len);
            return Effect::None;
        }
        let row = settings.rows.get(settings.list.selected).cloned();
        match key.code {
            KeyCode::Tab | KeyCode::BackTab => settings.in_sections = true,
            KeyCode::Char('h') | KeyCode::Left
                if !matches!(row.as_ref().map(|r| &r.edit), Some(Edit::Level { .. } | Edit::Pack { .. }))
                    || settings.section() == Section::General =>
            {
                self.back();
            }
            KeyCode::Enter | KeyCode::Char('l' | ' ' | '-' | '+') | KeyCode::Right => {
                let Some(row) = row else { return Effect::None };
                self.edit_row(&row, key.code);
            }
            KeyCode::Char('h') | KeyCode::Left => {
                if let Some(row) = row {
                    self.edit_row(&row, key.code);
                }
            }
            KeyCode::Delete | KeyCode::Char('D') => {
                if let Some(row) = row {
                    let label = row.label.trim().to_owned();
                    match row.edit {
                        Edit::None | Edit::Rule(_) => {}
                        edit => self.change_setting(&edit, None, &label),
                    }
                }
            }
            _ => {}
        }
        Effect::None
    }

    /// What Enter, space, left, right, minus and plus do on a row of the settings.
    #[allow(clippy::too_many_lines)]
    fn edit_row(&mut self, row: &settings::Row, code: KeyCode) {
        let label = row.label.trim().to_owned();
        match &row.edit {
            Edit::None => {}
            Edit::Rule(id) => {
                let catalog = self.checker.catalog();
                let Some(info) = catalog.rule(id) else { return };
                let Some(settings) = self.view().settings.as_ref() else { return };
                let (level, _) = settings.effective(catalog, info);
                let id = id.clone();
                match code {
                    KeyCode::Enter | KeyCode::Char('l') => {
                        if let Some(settings) = self.stack.last_mut().and_then(|v| v.settings.as_mut()) {
                            settings.rule = Some(id);
                            settings.list = ListState::default();
                            settings.rebuild(catalog);
                        }
                    }
                    KeyCode::Char(' ') => {
                        let target = if level == Level::Off { info.level } else { Level::Off };
                        let edit = Edit::Level { rule: id.clone(), scope: RuleScope::Project };
                        self.change_setting(&edit, Some(&Value::from(target.as_str())), short_rule(&id));
                    }
                    _ => {
                        let up = matches!(code, KeyCode::Right | KeyCode::Char('+'));
                        let target = settings::step_level(level, up);
                        let edit = Edit::Level { rule: id.clone(), scope: RuleScope::Project };
                        self.change_setting(&edit, Some(&Value::from(target.as_str())), short_rule(&id));
                    }
                }
            }
            Edit::Level { rule, .. } => {
                let current = settings::level_named(&row.value).unwrap_or(Level::Off);
                let target = match code {
                    KeyCode::Char(' ') => {
                        let own = self.checker.catalog().rule(rule).map_or(Level::Warning, |r| r.level);
                        if current == Level::Off { own } else { Level::Off }
                    }
                    KeyCode::Enter => {
                        let options = [Level::Off, Level::Note, Level::Warning, Level::Error];
                        let entries = options
                            .iter()
                            .enumerate()
                            .map(|(i, l)| MenuEntry {
                                key: char::from(b'1' + i as u8),
                                label: l.as_str().to_owned(),
                                action: MenuAction::Choose(row.edit.clone(), l.as_str().to_owned()),
                            })
                            .collect();
                        let selected = options.iter().position(|l| *l == current).unwrap_or(0);
                        self.mode = Mode::Menu(Menu {
                            title: format!("Level of {}", short_rule(rule)),
                            entries,
                            selected,
                        });
                        return;
                    }
                    other => settings::step_level(
                        current,
                        matches!(other, KeyCode::Right | KeyCode::Char('+' | 'l')),
                    ),
                };
                self.change_setting(&row.edit, Some(&Value::from(target.as_str())), &label);
            }
            Edit::Choice { options, .. } => {
                let selected = options.iter().position(|o| *o == row.value).unwrap_or(0);
                if matches!(code, KeyCode::Enter | KeyCode::Char(' ')) {
                    let entries = options
                        .iter()
                        .enumerate()
                        .map(|(i, o)| MenuEntry {
                            key: char::from(b'1' + (i as u8).min(8)),
                            label: o.clone(),
                            action: MenuAction::Choose(row.edit.clone(), o.clone()),
                        })
                        .collect();
                    self.mode = Mode::Menu(Menu { title: label, entries, selected });
                } else {
                    let up = matches!(code, KeyCode::Right | KeyCode::Char('+' | 'l'));
                    let next =
                        if up { (selected + 1).min(options.len() - 1) } else { selected.saturating_sub(1) };
                    let value = Value::from(options[next].as_str());
                    self.change_setting(&row.edit, Some(&value), &label);
                }
            }
            Edit::Pack { pattern } => {
                let current = settings::pack_tier(&row.value).to_owned();
                if matches!(code, KeyCode::Enter | KeyCode::Char(' ')) {
                    let field = |field| Edit::PackField { pattern: pattern.clone(), field };
                    let tiers = std::iter::once(settings::INHERIT).chain(tx0_config::Selection::NAMES);
                    let mut entries: Vec<MenuEntry> = tiers
                        .enumerate()
                        .map(|(i, name)| MenuEntry {
                            key: char::from(b'1' + i as u8),
                            label: format!("tier {name}"),
                            action: MenuAction::Choose(
                                field(tx0_config::edit::PackField::Tier),
                                name.to_owned(),
                            ),
                        })
                        .collect();
                    for (key, name) in
                        [('f', "fast"), ('p', "project"), ('d', "deep"), ('n', settings::INHERIT)]
                    {
                        entries.push(MenuEntry {
                            key,
                            label: format!("depth {name}"),
                            action: MenuAction::Choose(
                                field(tx0_config::edit::PackField::Depth),
                                name.to_owned(),
                            ),
                        });
                    }
                    let selected =
                        tx0_config::Selection::NAMES.iter().position(|n| *n == current).map_or(0, |i| i + 1);
                    self.mode =
                        Mode::Menu(Menu { title: format!("Tier and depth of {pattern}"), entries, selected });
                } else {
                    let up = matches!(code, KeyCode::Right | KeyCode::Char('+' | 'l'));
                    let next = settings::step_selection(&current, up);
                    self.change_setting(&row.edit, Some(&Value::from(next)), &label);
                }
            }
            Edit::Param { default: tx0_config::ParamValue::Bool(_), .. } if code == KeyCode::Char(' ') => {
                let value = Value::Boolean(row.value != "true");
                self.change_setting(&row.edit, Some(&value), &label);
            }
            edit => {
                if !matches!(code, KeyCode::Enter | KeyCode::Char(' ' | 'l') | KeyCode::Right) {
                    return;
                }
                let shown = match row.value.as_str() {
                    "none" | "no limit" | "nothing" => String::new(),
                    v => v.trim_end_matches('%').to_owned(),
                };
                self.mode = Mode::Edit { line: Line::new(&shown), edit: edit.clone(), label };
            }
        }
    }

    // The mouse.

    #[allow(clippy::too_many_lines)]
    pub(crate) fn mouse(&mut self, mouse: MouseEvent) -> Effect {
        let (x, y) = (mouse.column, mouse.row);
        let inside = |r: Rect| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
        let scroll = match mouse.kind {
            MouseEventKind::ScrollDown => 3,
            MouseEventKind::ScrollUp => -3,
            _ => 0,
        };
        match mouse.kind {
            MouseEventKind::Drag(MouseButton::Left) if self.dragging => {
                let body = self.hits.body;
                if body.width > 0 {
                    let share = (u32::from(x.saturating_sub(body.x)) * 100 / u32::from(body.width)) as u16;
                    self.split = share.clamp(20, 80);
                }
                return Effect::None;
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.dragging = false;
                return Effect::None;
            }
            _ => {}
        }
        // Popups take the clicks while they are open.
        match &mut self.mode {
            Mode::Menu(menu) => {
                if scroll != 0 {
                    return Effect::None;
                }
                if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                    let hit = self.hits.menu.iter().find(|(r, _)| inside(*r)).map(|(_, i)| *i);
                    let action = hit.and_then(|i| menu.entries.get(i)).map(|e| e.action.clone());
                    self.mode = Mode::Normal;
                    if let Some(action) = action {
                        return self.menu_action(action);
                    }
                }
                return Effect::None;
            }
            Mode::Command(prompt) => {
                if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                    if let Some(i) = self.hits.candidates.iter().find(|(r, _)| inside(*r)).map(|(_, i)| *i) {
                        prompt.selected = Some(i);
                        prompt.accept();
                        prompt.complete(&self.model, &self.catalog_rules);
                    } else {
                        self.mode = Mode::Normal;
                    }
                }
                return Effect::None;
            }
            Mode::Help(scroll_at) => {
                if scroll != 0 {
                    *scroll_at = scroll_at.saturating_add_signed(scroll);
                } else if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                    self.mode = Mode::Normal;
                }
                return Effect::None;
            }
            Mode::Confirm(_) | Mode::Reason(_) | Mode::Edit { .. } => return Effect::None,
            Mode::Welcome => {
                if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                    self.dismiss_welcome();
                }
                return Effect::None;
            }
            Mode::Prefix(_) | Mode::Filter(_) => {
                if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                    self.mode = Mode::Normal;
                }
            }
            Mode::Normal => {}
        }
        if scroll != 0 {
            self.wheel(x, y, scroll);
            return Effect::None;
        }
        if mouse.kind != MouseEventKind::Down(MouseButton::Left) {
            return Effect::None;
        }
        let double = self
            .last_click
            .is_some_and(|(cx, cy, at)| cx == x && cy == y && at.elapsed() < Duration::from_millis(400));
        self.last_click = Some((x, y, Instant::now()));
        if self.hits.divider.is_some_and(|d| x.abs_diff(d) <= 1) && inside(self.hits.body) {
            self.dragging = true;
            return Effect::None;
        }
        if let Some(depth) = self.hits.crumbs.iter().find(|(r, _)| inside(*r)).map(|(_, d)| *d) {
            self.go_to(depth);
            return Effect::None;
        }
        if let Some(key) = self.hits.hints.iter().find(|(r, _)| inside(*r)).map(|(_, k)| *k) {
            return self.key(key);
        }
        let kind = self.view().kind;
        match kind {
            Kind::Overview => {
                if let Some(i) = self.hits.tiles.iter().position(|r| inside(*r)) {
                    let overview = &mut self.view_mut().overview;
                    let again = overview.pane == OverviewPane::Areas && overview.area == i;
                    overview.pane = OverviewPane::Areas;
                    overview.area = i;
                    if again || double {
                        self.open();
                    }
                } else {
                    for (rect, pane) in [
                        (self.hits.top_rules, OverviewPane::Rules),
                        (self.hits.top_files, OverviewPane::Files),
                    ] {
                        if inside(rect) {
                            let row = usize::from(y - rect.y);
                            let overview = &mut self.view_mut().overview;
                            let state = if pane == OverviewPane::Rules {
                                &mut overview.rules
                            } else {
                                &mut overview.files
                            };
                            let index = state.offset + row;
                            let again = overview.pane == pane && state.selected == index;
                            state.selected = index;
                            overview.pane = pane;
                            let len = if pane == OverviewPane::Rules {
                                self.model.stats.top_rules.len()
                            } else {
                                self.model.stats.top_files.len()
                            };
                            if index < len && (again || double) {
                                self.open();
                            }
                        }
                    }
                }
            }
            Kind::Groups(_) | Kind::Findings => {
                let list = self.hits.list;
                if inside(list) {
                    let view = self.view_mut();
                    view.preview_focus = false;
                    let index = view.list.offset + usize::from(y - list.y);
                    if index < view.len() {
                        let again = view.list.selected == index;
                        view.list.selected = index;
                        view.preview_scroll = 0;
                        if again || double {
                            self.open();
                        }
                    }
                } else if inside(self.hits.preview) {
                    self.view_mut().preview_focus = true;
                    if double {
                        self.open();
                    }
                }
            }
            Kind::Settings => {
                let (sections, rows) = (self.hits.sections, self.hits.rows);
                let catalog = self.checker.catalog();
                let Some(settings) = self.stack.last_mut().and_then(|v| v.settings.as_mut()) else {
                    return Effect::None;
                };
                if inside(sections) {
                    let i = usize::from(y - sections.y);
                    if i < Section::ALL.len() {
                        settings.section = i;
                        settings.in_sections = true;
                        settings.rule = None;
                        settings.list = ListState::default();
                        settings.rebuild(catalog);
                    }
                } else if inside(rows) {
                    let index = settings.list.offset + usize::from(y - rows.y);
                    if index < settings.rows.len() {
                        let again = settings.list.selected == index && !settings.in_sections;
                        settings.in_sections = false;
                        settings.list.selected = index;
                        if again || double {
                            let row = settings.rows[index].clone();
                            self.edit_row(&row, KeyCode::Enter);
                        }
                    }
                }
            }
            Kind::Detail => {}
        }
        Effect::None
    }

    fn wheel(&mut self, x: u16, y: u16, delta: isize) {
        let inside = |r: Rect| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
        let (list, preview, code) = (self.hits.list, self.hits.preview, self.hits.code);
        let rows_height = usize::from(self.hits.rows.height);
        let kind = self.view().kind;
        let view = self.view_mut();
        match kind {
            Kind::Groups(_) | Kind::Findings if inside(list) => {
                let len = view.len();
                view.list.wheel(delta, usize::from(list.height), len);
            }
            Kind::Groups(_) | Kind::Findings if inside(preview) => {
                view.preview_scroll = view.preview_scroll.saturating_add_signed(delta);
            }
            Kind::Detail if inside(code) => {
                let current = view.detail.scroll.unwrap_or(0);
                view.detail.scroll = Some(current.saturating_add_signed(delta));
            }
            Kind::Settings => {
                if let Some(s) = &mut view.settings {
                    let len = s.rows.len();
                    s.list.wheel(delta, rows_height, len);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{App, SOURCE_BYTES, Theme, Tier, source_weight};
    use tx0_tui::ColorMode;

    #[test]
    fn sources_kept_stay_within_their_bytes() {
        let (requests, _incoming) = std::sync::mpsc::channel();
        let theme = Theme::new(true, ColorMode::TrueColor, true);
        let root = std::env::temp_dir().join(format!("tx0-ui-sources-{}", std::process::id()));
        let mut app = App::new(crate::check::checker(), theme, root, Tier::Strict, requests);
        // 2 MiB each, 8 MiB by weight: 400 of them would take 3 GiB.
        let text = "x\n".repeat(1 << 20);
        for i in 0..400 {
            app.keep_source(&format!("f{i}.txt"), text.clone(), None);
            assert!(app.source_bytes <= SOURCE_BYTES, "{} bytes after {i}", app.source_bytes);
            let sum: usize = app.sources.values().map(|s| source_weight(&s.text)).sum();
            assert_eq!(app.source_bytes, sum);
        }
        assert!(app.sources.contains_key("f399.txt"), "the newest is kept");
        assert!(!app.sources.contains_key("f0.txt"), "the oldest went");
        app.forget_source("f399.txt");
        let sum: usize = app.sources.values().map(|s| source_weight(&s.text)).sum();
        assert_eq!(app.source_bytes, sum);
    }
}
