//! The views of the drill-down stack: the overview, grouped lists (areas, rules, files and
//! the rest), the list of findings, a finding in its file, and the settings. A view keeps its
//! scope, its filter, its cursor and the rows it shows; it rebuilds them only when the
//! findings or the filters changed since, and a long list is searched in slices.

use std::time::Instant;

use super::model::{Group, Key, Model, Scope, Search, fuzzy};
use super::settings::Settings;

/// Lists at least this long are searched in slices between frames.
pub(crate) const SLICED: usize = 20_000;

/// The cursor and the first row shown of a list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ListState {
    pub(crate) selected: usize,
    pub(crate) offset: usize,
}

impl ListState {
    pub(crate) fn select(&mut self, index: usize, len: usize) {
        self.selected = index.min(len.saturating_sub(1));
    }

    pub(crate) fn move_by(&mut self, delta: isize, len: usize) {
        let target = self.selected.saturating_add_signed(delta);
        self.select(target, len);
    }

    /// Keeps the cursor within the `height` rows shown, scrolling as little as possible and
    /// keeping a row of context above and below where there is room.
    pub(crate) fn scroll(&mut self, height: usize, len: usize) {
        if height == 0 {
            return;
        }
        self.selected = self.selected.min(len.saturating_sub(1));
        let margin = usize::from(height > 6);
        if self.selected < self.offset + margin {
            self.offset = self.selected.saturating_sub(margin);
        } else if self.selected + margin >= self.offset + height {
            self.offset = (self.selected + margin + 1).saturating_sub(height);
        }
        self.offset = self.offset.min(len.saturating_sub(height));
    }

    /// Scrolls without moving the cursor out of view, as the mouse wheel does.
    pub(crate) fn wheel(&mut self, delta: isize, height: usize, len: usize) {
        let max = len.saturating_sub(height);
        self.offset = self.offset.saturating_add_signed(delta).min(max);
        self.selected =
            self.selected.clamp(self.offset, (self.offset + height).saturating_sub(1).max(self.offset));
        self.select(self.selected, len);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Overview,
    Groups(Key),
    Findings,
    Detail,
    Settings,
}

/// Which pane of the overview has the focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum OverviewPane {
    #[default]
    Areas,
    Rules,
    Files,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Overview {
    pub(crate) pane: OverviewPane,
    pub(crate) area: usize,
    pub(crate) rules: ListState,
    pub(crate) files: ListState,
}

/// A finding shown in its file.
#[derive(Clone, Debug, Default)]
pub(crate) struct Detail {
    /// The finding's id and file.
    pub(crate) id: String,
    pub(crate) path: String,
    /// The first line shown, or `None` to place the finding a third down the view.
    pub(crate) scroll: Option<usize>,
}

/// What the cursor is on, so it stays there when the rows change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Anchor {
    #[default]
    None,
    Group(u32),
    Item(String),
}

#[derive(Debug)]
pub(crate) struct View {
    pub(crate) kind: Kind,
    pub(crate) scope: Scope,
    pub(crate) list: ListState,
    pub(crate) query: String,
    /// Grouped rows before the filter, and the rows shown with the matched positions of
    /// their labels.
    pub(crate) groups: Vec<Group>,
    pub(crate) shown: Vec<(usize, Vec<usize>)>,
    /// The findings of the scope, and the search over them while there is a filter.
    pub(crate) findings: Vec<u32>,
    pub(crate) search: Option<Search>,
    /// The model version the rows were built for.
    pub(crate) built: Option<u64>,
    pub(crate) anchor: Anchor,
    pub(crate) overview: Overview,
    pub(crate) detail: Detail,
    /// The finding's code beside a list has the focus, and how far it is scrolled.
    pub(crate) preview_focus: bool,
    pub(crate) preview_scroll: usize,
    pub(crate) settings: Option<Box<Settings>>,
}

impl View {
    pub(crate) fn new(kind: Kind, scope: Scope) -> Self {
        Self {
            kind,
            scope,
            list: ListState::default(),
            query: String::new(),
            groups: Vec::new(),
            shown: Vec::new(),
            findings: Vec::new(),
            search: None,
            built: None,
            anchor: Anchor::None,
            overview: Overview::default(),
            detail: Detail::default(),
            preview_focus: false,
            preview_scroll: 0,
            settings: None,
        }
    }

    /// The number of rows the list shows now.
    pub(crate) fn len(&self) -> usize {
        match self.kind {
            Kind::Groups(_) => self.shown.len(),
            Kind::Findings => self.rows().len(),
            _ => 0,
        }
    }

    /// The findings shown, as indices into the model's items.
    pub(crate) fn rows(&self) -> &[u32] {
        match &self.search {
            Some(search) => &search.matched,
            None => &self.findings,
        }
    }

    pub(crate) fn selected_group(&self) -> Option<&Group> {
        let (i, _) = self.shown.get(self.list.selected)?;
        self.groups.get(*i)
    }

    pub(crate) fn selected_item(&self) -> Option<usize> {
        self.rows().get(self.list.selected).map(|&i| i as usize)
    }

    /// What the cursor is on now.
    pub(crate) fn current_anchor(&self, model: &Model) -> Anchor {
        match self.kind {
            Kind::Groups(_) => self.selected_group().map_or(Anchor::None, |g| Anchor::Group(g.value)),
            Kind::Findings => self
                .selected_item()
                .and_then(|i| model.items.get(i))
                .map_or(Anchor::None, |item| Anchor::Item(item.id.clone())),
            _ => Anchor::None,
        }
    }

    /// Rebuilds the rows when the findings or filters changed, keeping the cursor on what
    /// it was on.
    pub(crate) fn refresh(&mut self, model: &Model) {
        if self.built == Some(model.version) {
            return;
        }
        if self.built.is_some() {
            self.anchor = self.current_anchor(model);
        }
        self.built = Some(model.version);
        match self.kind {
            Kind::Groups(key) => {
                self.groups = model.groups(&self.scope, key);
                self.filter_groups(model, key);
            }
            Kind::Findings => {
                self.findings = model.findings(&self.scope);
                self.search = if self.query.trim().is_empty() {
                    None
                } else {
                    Some(Search::new(&self.query, self.findings.clone()))
                };
                self.run_search(model, None);
            }
            _ => {}
        }
        self.restore(model);
    }

    /// Changes the filter: groups are filtered at once, findings searched from the matches
    /// of the previous filter when this one extends it.
    pub(crate) fn set_query(&mut self, query: &str, model: &Model) {
        if query == self.query {
            return;
        }
        query.clone_into(&mut self.query);
        match self.kind {
            Kind::Groups(key) => {
                self.filter_groups(model, key);
                // The best match comes first; start there.
                self.list = ListState::default();
            }
            Kind::Findings => {
                self.search = if query.trim().is_empty() {
                    None
                } else {
                    let all = || self.findings.clone();
                    Some(match self.search.take() {
                        Some(search) => search.refine(query, all),
                        None => Search::new(query, all()),
                    })
                };
                self.list = ListState::default();
                self.run_search(model, None);
            }
            _ => {}
        }
    }

    fn filter_groups(&mut self, model: &Model, key: Key) {
        let query = self.query.trim();
        if query.is_empty() {
            self.shown = (0..self.groups.len()).map(|i| (i, Vec::new())).collect();
            return;
        }
        let mut scored: Vec<(i64, usize, Vec<usize>)> = self
            .groups
            .iter()
            .enumerate()
            .filter_map(|(i, g)| {
                let label = model.label(key, g.value);
                fuzzy(query, &label).map(|(score, matched)| (score, i, matched))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        self.shown = scored.into_iter().map(|(_, i, m)| (i, m)).collect();
    }

    /// Searches on until `deadline`; small lists are searched completely at once. Returns
    /// whether the search is done.
    pub(crate) fn run_search(&mut self, model: &Model, deadline: Option<Instant>) -> bool {
        let Some(search) = &mut self.search else { return true };
        let deadline = match deadline {
            _ if self.findings.len() < SLICED => Instant::now() + std::time::Duration::from_secs(3600),
            Some(deadline) => deadline,
            // The first slice is short, so a key is answered at once.
            None => Instant::now() + std::time::Duration::from_millis(4),
        };
        search.step(model, deadline);
        search.done()
    }

    pub(crate) fn searching(&self) -> bool {
        self.search.as_ref().is_some_and(|s| !s.done())
    }

    /// Puts the cursor back on the anchor, or keeps its place.
    fn restore(&mut self, model: &Model) {
        let len = self.len();
        let found = match &self.anchor {
            Anchor::Group(value) => self.shown.iter().position(|(i, _)| self.groups[*i].value == *value),
            Anchor::Item(id) => self.rows().iter().position(|&i| model.items[i as usize].id == *id),
            Anchor::None => None,
        };
        self.list.select(found.unwrap_or(self.list.selected), len);
    }
}
