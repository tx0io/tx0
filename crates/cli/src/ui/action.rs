//! Everything a person can do in `tx0 ui`, by name: the buttons, the menus of the filter
//! chips and the command palette all list these, and keys and clicks run them.

use tx0_config::Tier;
use tx0_diagnostics::{Applicability, Severity};
use tx0_tui::widgets::{InputAction, InputLine, ListState};
use tx0_tui::{Key, KeyCode, Rect};

use super::model::{Group, fuzzy};
use super::{App, Tab, words};

/// Something the interface can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Fix,
    Suppress,
    Edit,
    CopyId,
    NextFinding,
    PreviousFinding,
    NextPane,
    Open,
    Search,
    ClearFilters,
    CycleGroup,
    GroupMenu,
    Group(Group),
    CycleLevel,
    LevelMenu,
    Level(Option<Severity>),
    ToggleNew,
    NewMenu,
    OnlyNew(bool),
    CycleTier,
    TierMenu,
    Tier(Tier),
    Tab(Tab),
    Rerun,
    Palette,
    Help,
    Quit,
    /// Applies the fix that waits for a yes.
    Confirm,
    /// Leaves a prompt, a menu or the palette without doing anything.
    Cancel,
    /// Accepts what was typed into a prompt.
    Submit,
    DismissHint,
}

/// A line of a menu or of the palette.
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub(crate) label: String,
    pub(crate) key: &'static str,
    /// The part of the interface it belongs to, shown beside it in the palette.
    pub(crate) section: &'static str,
    pub(crate) action: Action,
    /// The value in effect, marked in menus.
    pub(crate) current: bool,
}

/// A list to choose from: the command palette, with a line to search it, or the menu of a
/// chip.
#[derive(Clone, Debug)]
pub(crate) struct Picker {
    pub(crate) title: String,
    pub(crate) query: Option<InputLine>,
    pub(crate) entries: Vec<Entry>,
    /// Indices of the entries that match the query, with the matched byte positions.
    pub(crate) shown: Vec<(usize, Vec<usize>)>,
    pub(crate) state: ListState,
    /// The chip a menu opened from; a palette has none and sits in the middle.
    pub(crate) anchor: Option<Rect>,
}

/// What a key did to a picker.
pub(crate) enum Picked {
    Run(Action),
    Close,
    Stay,
}

impl Picker {
    pub(crate) fn palette(entries: Vec<Entry>) -> Self {
        let mut picker = Self {
            title: "All actions".into(),
            query: Some(InputLine::default()),
            entries,
            shown: Vec::new(),
            state: ListState::default(),
            anchor: None,
        };
        picker.filter();
        picker
    }

    pub(crate) fn menu(title: &str, entries: Vec<Entry>, anchor: Option<Rect>) -> Self {
        let selected = entries.iter().position(|e| e.current).unwrap_or(0);
        let shown = (0..entries.len()).map(|i| (i, Vec::new())).collect();
        Self {
            title: title.into(),
            query: None,
            entries,
            shown,
            state: ListState { selected, offset: 0 },
            anchor,
        }
    }

    /// Keeps the entries whose label matches the query, best first.
    pub(crate) fn filter(&mut self) {
        let query = self.query.as_ref().map_or("", |q| q.text.trim());
        let mut scored: Vec<(i64, usize, Vec<usize>)> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| fuzzy(query, &e.label).map(|(score, matched)| (score, i, matched)))
            .collect();
        if !query.is_empty() {
            scored.sort_by_key(|(score, i, _)| (std::cmp::Reverse(*score), *i));
        }
        self.shown = scored.into_iter().map(|(_, i, matched)| (i, matched)).collect();
        self.state = ListState::default();
    }

    pub(crate) fn selected(&self) -> Option<Action> {
        self.shown.get(self.state.selected).map(|(i, _)| self.entries[*i].action)
    }

    pub(crate) fn key(&mut self, key: Key) -> Picked {
        let len = self.shown.len();
        match key.code {
            KeyCode::Esc => return Picked::Close,
            KeyCode::Enter => return self.selected().map_or(Picked::Close, Picked::Run),
            KeyCode::Down => self.state.move_by(1, len),
            KeyCode::Up => self.state.move_by(-1, len),
            KeyCode::PageDown => self.state.move_by(8, len),
            KeyCode::PageUp => self.state.move_by(-8, len),
            KeyCode::Char('n' | 'j') if key.mods.contains(tx0_tui::Mods::CTRL) => self.state.move_by(1, len),
            KeyCode::Char('p' | 'k') if key.mods.contains(tx0_tui::Mods::CTRL) => self.state.move_by(-1, len),
            _ => match &mut self.query {
                Some(line) => match line.handle(key) {
                    InputAction::Changed => self.filter(),
                    InputAction::Cancel => return Picked::Close,
                    _ => {}
                },
                // A menu also moves with j and k.
                None => match key.code {
                    KeyCode::Char('j') => self.state.move_by(1, len),
                    KeyCode::Char('k') => self.state.move_by(-1, len),
                    KeyCode::Char('q') => return Picked::Close,
                    _ => {}
                },
            },
        }
        Picked::Stay
    }
}

impl Action {
    /// Whether the action can run now.
    pub(crate) fn available(self, app: &App) -> bool {
        let selected = app.model.selected_item();
        match self {
            Self::Fix => selected.is_some_and(|i| i.finding.fix.is_some()),
            Self::Suppress | Self::Edit | Self::CopyId | Self::Tab(_) => selected.is_some(),
            Self::NextFinding | Self::PreviousFinding => app.model.shown > 1,
            Self::ClearFilters => app.model.filters_active(),
            _ => true,
        }
    }
}

/// The key an action answers to, as the interface shows it.
pub(crate) fn key_of(action: Action) -> &'static str {
    match action {
        Action::Fix => "f",
        Action::Suppress => "s",
        Action::Edit => "e",
        Action::CopyId => "y",
        Action::NextFinding => "n",
        Action::PreviousFinding => "N",
        Action::NextPane => "Tab",
        Action::Open | Action::Confirm | Action::Submit | Action::DismissHint => "Enter",
        Action::Search => "/",
        Action::ClearFilters => "x",
        Action::CycleGroup | Action::GroupMenu | Action::Group(_) => "o",
        Action::CycleLevel | Action::LevelMenu | Action::Level(_) => "L",
        Action::ToggleNew | Action::NewMenu | Action::OnlyNew(_) => "d",
        Action::CycleTier | Action::TierMenu | Action::Tier(_) => "t",
        Action::Tab(Tab::Rule) => "1",
        Action::Tab(Tab::Fix) => "2",
        Action::Tab(Tab::Details) => "3",
        Action::Rerun => "r",
        Action::Palette => ":",
        Action::Help => "?",
        Action::Quit => "q",
        Action::Cancel => "Esc",
    }
}

/// The name of a group in a sentence: "file".
pub(crate) fn group_noun(group: Group) -> &'static str {
    match group {
        Group::File => "file",
        Group::Rule => "rule",
        Group::Language => "language",
        Group::Level => "level",
        Group::Tier => "tier",
        Group::Delta => "new or known",
    }
}

/// What the level filter shows, in words.
pub(crate) fn level_words(level: Option<Severity>) -> &'static str {
    match level {
        None => "all",
        Some(Severity::Warning) => "warnings and errors",
        Some(Severity::Error) => "errors only",
        Some(Severity::Note) => "notes and above",
    }
}

fn entry(label: impl Into<String>, section: &'static str, action: Action) -> Entry {
    Entry { label: label.into(), key: key_of(action), section, action, current: false }
}

/// The entries of the group menu.
pub(crate) fn group_entries(app: &App) -> Vec<Entry> {
    Group::ALL
        .iter()
        .map(|&g| Entry {
            current: app.model.group() == g,
            ..entry(format!("Group by {}", group_noun(g)), "Show", Action::Group(g))
        })
        .collect()
}

pub(crate) fn level_entries(app: &App) -> Vec<Entry> {
    [None, Some(Severity::Warning), Some(Severity::Error)]
        .into_iter()
        .map(|level| {
            let label = match level {
                None => "Show all levels: errors, warnings and notes",
                Some(Severity::Error) => "Show errors only",
                _ => "Show warnings and errors",
            };
            Entry { current: app.model.filters.level == level, ..entry(label, "Show", Action::Level(level)) }
        })
        .collect()
}

pub(crate) fn new_entries(app: &App) -> Vec<Entry> {
    [false, true]
        .into_iter()
        .map(|only| {
            let label = if only {
                "Show only new findings, not in the baseline or the last recorded check"
            } else {
                "Show all findings, new and known"
            };
            Entry {
                current: app.model.filters.only_new == only,
                ..entry(label, "Show", Action::OnlyNew(only))
            }
        })
        .collect()
}

pub(crate) fn tier_entries(app: &App) -> Vec<Entry> {
    Tier::ALL
        .iter()
        .map(|&t| Entry {
            current: app.tier == t,
            ..entry(format!("Check with tier {}", words::tier_choice(t)), "Check", Action::Tier(t))
        })
        .collect()
}

/// Every action that can run now, for the palette, in a fixed order.
pub(crate) fn palette_entries(app: &App) -> Vec<Entry> {
    let fix = app.model.selected_item().and_then(|i| i.finding.fix.as_ref()).map(|f| f.applicability);
    let fix_label = match fix {
        Some(Applicability::Safe) => "Apply the fix (safe: keeps what the code does)",
        Some(Applicability::Unsafe) => "Apply the fix (asks first: it may change what the code does)",
        _ => "Show the suggested fix",
    };
    let search = format!("Search the {}s by name", group_noun(app.model.group()));
    let mut out = vec![
        entry(fix_label, "Finding", Action::Fix),
        entry("Suppress this finding, with a reason", "Finding", Action::Suppress),
        entry("Open the file in your editor at this line", "Finding", Action::Edit),
        entry("Copy the finding's id", "Finding", Action::CopyId),
        entry("Show what the rule finds and how to configure it", "Finding", Action::Tab(Tab::Rule)),
        entry("Show the fix as a diff", "Finding", Action::Tab(Tab::Fix)),
        entry("Show the finding's details", "Finding", Action::Tab(Tab::Details)),
        entry("Next finding", "Move", Action::NextFinding),
        entry("Previous finding", "Move", Action::PreviousFinding),
        entry("Next pane", "Move", Action::NextPane),
        entry(search, "Show", Action::Search),
        entry("Clear the search and the filters", "Show", Action::ClearFilters),
    ];
    out.extend(group_entries(app).into_iter().filter(|e| !e.current));
    out.extend(level_entries(app).into_iter().filter(|e| !e.current));
    out.extend(new_entries(app).into_iter().filter(|e| !e.current));
    out.extend(tier_entries(app).into_iter().filter(|e| !e.current));
    out.push(entry("Check everything again and reread tx0.toml", "Check", Action::Rerun));
    out.push(entry("Show all keys", "Help", Action::Help));
    out.push(entry("Quit tx0 ui", "Help", Action::Quit));
    out.retain(|e| e.action.available(app));
    out
}
