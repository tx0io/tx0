//! The findings as the interface shows them: grouped into rows, filtered, searched, and
//! with a selection that stays on the same finding when the findings change.

use std::collections::HashMap;
use std::time::Instant;

use tx0_config::Tier;
use tx0_diagnostics::{Finding, Severity};
use tx0_tui::widgets::ListState;

/// A finding with what the interface needs to show and group it.
#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub(crate) finding: Finding,
    pub(crate) id: String,
    /// Not in the baseline or the last recorded check.
    pub(crate) fresh: bool,
    pub(crate) language: &'static str,
    pub(crate) tier: Tier,
    /// When the finding appeared while the interface was open, for a brief highlight.
    pub(crate) appeared: Option<Instant>,
}

/// What the rows on the left are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    File,
    Rule,
    Language,
    Level,
    Tier,
    Delta,
}

impl Group {
    pub(crate) const ALL: [Self; 6] =
        [Self::File, Self::Rule, Self::Language, Self::Level, Self::Tier, Self::Delta];

    pub(crate) fn next(self) -> Self {
        let i = Self::ALL.iter().position(|g| *g == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::File => "Files",
            Self::Rule => "Rules",
            Self::Language => "Languages",
            Self::Level => "Levels",
            Self::Tier => "Tiers",
            Self::Delta => "New and existing",
        }
    }

    /// The key rows are sorted and merged by, borrowed from the item where it can be.
    fn key(self, item: &Item) -> &str {
        match self {
            Self::File => &item.finding.path,
            Self::Rule => &item.finding.rule,
            Self::Language => item.language,
            Self::Level => match item.finding.severity {
                Severity::Error => "0",
                Severity::Warning => "1",
                Severity::Note => "2",
            },
            Self::Tier => match item.tier {
                Tier::Default => "0",
                Tier::Recommended => "1",
                Tier::Strict => "2",
                Tier::All => "3",
            },
            Self::Delta => {
                if item.fresh {
                    "0"
                } else {
                    "1"
                }
            }
        }
    }

    /// What a row shows for its findings.
    fn label(self, item: &Item) -> String {
        match self {
            Self::File => item.finding.path.clone(),
            Self::Rule => item.finding.rule.strip_prefix("tx0/").unwrap_or(&item.finding.rule).to_owned(),
            Self::Language => item.language.to_owned(),
            Self::Level => item.finding.severity.as_str().to_owned(),
            Self::Tier => item.tier.as_str().to_owned(),
            Self::Delta => if item.fresh { "new" } else { "existing" }.to_owned(),
        }
    }
}

/// Which findings are shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Filters {
    /// The lowest level shown; all when `None`.
    pub(crate) level: Option<Severity>,
    pub(crate) only_new: bool,
    /// Fuzzy search over the row labels.
    pub(crate) query: String,
}

impl Filters {
    fn admits(&self, item: &Item) -> bool {
        self.level.is_none_or(|level| item.finding.severity <= level) && (!self.only_new || item.fresh)
    }
}

/// Where the selection is: the row's key, the finding's id and its position in the row.
pub(crate) type Anchor = (Option<String>, Option<String>, usize);

/// A row on the left: a file, a rule or another group, with its findings.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub(crate) key: String,
    pub(crate) label: String,
    /// Errors, warnings and notes.
    pub(crate) counts: [usize; 3],
    pub(crate) fresh: usize,
    /// Indices into the items, in output order.
    pub(crate) items: Vec<u32>,
    /// Byte positions of the label that the search matched.
    pub(crate) matched: Vec<usize>,
}

#[derive(Debug, Default)]
pub(crate) struct Model {
    pub(crate) items: Vec<Item>,
    pub(crate) group: GroupState,
    pub(crate) filters: Filters,
    pub(crate) rows: Vec<Row>,
    /// The rows before the search, and the query the shown rows matched.
    all_rows: Vec<Row>,
    searched: String,
    pub(crate) rows_state: ListState,
    pub(crate) findings_state: ListState,
    /// Findings that pass the filters, and the files they are in.
    pub(crate) shown: usize,
    pub(crate) shown_files: usize,
}

/// The grouping, with a default for `Default`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GroupState(pub(crate) Group);

impl Default for GroupState {
    fn default() -> Self {
        Self(Group::File)
    }
}

impl Model {
    pub(crate) fn group(&self) -> Group {
        self.group.0
    }

    pub(crate) fn set_group(&mut self, group: Group) {
        let selected = self.selected_item().map(|item| item.id.clone());
        self.group = GroupState(group);
        self.rows_state = ListState::default();
        self.rebuild();
        // Keep the finding: select the row that holds it now.
        if let Some(id) = selected {
            self.select_id(&id);
        }
    }

    /// Whether a search or a filter hides findings.
    pub(crate) fn filters_active(&self) -> bool {
        self.filters.level.is_some() || self.filters.only_new || !self.filters.query.trim().is_empty()
    }

    /// Removes the search and the filters.
    pub(crate) fn clear_filters(&mut self) {
        self.filters = Filters::default();
        self.rebuild();
    }

    pub(crate) fn selected_row(&self) -> Option<&Row> {
        self.rows.get(self.rows_state.selected)
    }

    pub(crate) fn selected_index(&self) -> Option<usize> {
        let row = self.selected_row()?;
        row.items.get(self.findings_state.selected).map(|&i| i as usize)
    }

    pub(crate) fn selected_item(&self) -> Option<&Item> {
        self.selected_index().and_then(|i| self.items.get(i))
    }

    /// Replaces all items, keeping the selection on the same finding where it still exists.
    pub(crate) fn replace(&mut self, items: Vec<Item>) {
        let previous = self.anchor();
        self.items = items;
        self.rebuild_at(previous);
    }

    /// Replaces all items, keeping the selection that `anchor` took before they changed.
    pub(crate) fn replace_at(&mut self, items: Vec<Item>, anchor: Anchor) {
        self.items = items;
        self.rebuild_at(anchor);
    }

    /// The selected row key, finding id and position, to restore after a change.
    pub(crate) fn anchor(&self) -> Anchor {
        (
            self.selected_row().map(|r| r.key.clone()),
            self.selected_item().map(|i| i.id.clone()),
            self.findings_state.selected,
        )
    }

    pub(crate) fn rebuild(&mut self) {
        let previous = self.anchor();
        self.rebuild_at(previous);
    }

    fn rebuild_at(&mut self, (row_key, id, position): Anchor) {
        let group = self.group();
        let mut rows: Vec<Row> = Vec::new();
        let mut by_key: HashMap<&str, usize> = HashMap::new();
        let mut shown = 0;
        let mut shown_files = 0;
        let mut last_path: Option<&str> = None;
        let new_row = |item: &Item| Row {
            key: group.key(item).to_owned(),
            label: group.label(item),
            counts: [0; 3],
            fresh: 0,
            items: Vec::new(),
            matched: Vec::new(),
        };
        for (i, item) in self.items.iter().enumerate() {
            if !self.filters.admits(item) {
                continue;
            }
            shown += 1;
            // Items come sorted by path, so a new path is a new file.
            if last_path != Some(item.finding.path.as_str()) {
                shown_files += 1;
                last_path = Some(item.finding.path.as_str());
            }
            let key = group.key(item);
            // Items come sorted by path, so file rows only ever extend the last row.
            let index = if group == Group::File {
                match rows.last() {
                    Some(row) if row.key == key => rows.len() - 1,
                    _ => {
                        rows.push(new_row(item));
                        rows.len() - 1
                    }
                }
            } else {
                *by_key.entry(key).or_insert_with(|| {
                    rows.push(new_row(item));
                    rows.len() - 1
                })
            };
            let row = &mut rows[index];
            row.counts[item.finding.severity as usize] += 1;
            row.fresh += usize::from(item.fresh);
            row.items.push(u32::try_from(i).unwrap_or(u32::MAX));
        }
        if group != Group::File {
            rows.sort_by(|a, b| a.key.cmp(&b.key));
        }
        self.shown = shown;
        self.shown_files = shown_files;
        self.all_rows = rows;
        self.searched.clear();
        self.apply_query((row_key, id, position));
    }

    /// Changes the search; a query that extends the last one only narrows its matches.
    pub(crate) fn search(&mut self, query: &str) {
        let anchor = self.anchor();
        query.clone_into(&mut self.filters.query);
        self.apply_query(anchor);
    }

    fn apply_query(&mut self, (row_key, id, position): Anchor) {
        let query = self.filters.query.trim().to_owned();
        let narrowing = !self.searched.is_empty() && query.starts_with(&self.searched);
        let rows: Vec<Row> = if query.is_empty() {
            self.all_rows.clone()
        } else if narrowing {
            std::mem::take(&mut self.rows)
        } else {
            self.all_rows.clone()
        };
        let mut rows = rows;
        if !query.is_empty() {
            let mut scored: Vec<(i64, Row)> = rows
                .into_iter()
                .filter_map(|mut row| {
                    let (score, matched) = fuzzy(&query, &row.label)?;
                    row.matched = matched;
                    Some((score, row))
                })
                .collect();
            // Best matches first; equal scores keep their order.
            scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
            rows = scored.into_iter().map(|(_, row)| row).collect();
        }
        self.rows = rows;
        self.searched = query;
        let row = row_key.and_then(|key| self.rows.iter().position(|r| r.key == key));
        self.rows_state.select(row.unwrap_or(self.rows_state.selected), self.rows.len());
        let found = id
            .as_ref()
            .and_then(|id| self.selected_row()?.items.iter().position(|&i| self.items[i as usize].id == *id));
        let len = self.selected_row().map_or(0, |r| r.items.len());
        self.findings_state.select(found.unwrap_or(position), len);
    }

    /// Selects the finding with `id`, wherever it is.
    pub(crate) fn select_id(&mut self, id: &str) -> bool {
        for (r, row) in self.rows.iter().enumerate() {
            if let Some(f) = row.items.iter().position(|&i| self.items[i as usize].id == id) {
                self.rows_state.select(r, self.rows.len());
                self.findings_state = ListState { selected: f, offset: 0 };
                return true;
            }
        }
        false
    }

    /// Moves to the next or previous finding, on to the next or previous row at the ends.
    pub(crate) fn step(&mut self, forward: bool) {
        let Some(row) = self.selected_row() else { return };
        let len = row.items.len();
        let at = self.findings_state.selected;
        if forward && at + 1 < len {
            self.findings_state.selected += 1;
        } else if !forward && at > 0 {
            self.findings_state.selected -= 1;
        } else if self.rows.len() > 1 {
            let rows = self.rows.len();
            let next = if forward {
                (self.rows_state.selected + 1) % rows
            } else {
                (self.rows_state.selected + rows - 1) % rows
            };
            self.rows_state.selected = next;
            let len = self.rows[next].items.len();
            self.findings_state =
                ListState { selected: if forward { 0 } else { len.saturating_sub(1) }, offset: 0 };
        }
    }

    /// Moves the row selection; the finding selection starts at the top of the new row.
    pub(crate) fn move_row(&mut self, delta: isize) {
        let before = self.rows_state.selected;
        self.rows_state.move_by(delta, self.rows.len());
        if self.rows_state.selected != before {
            self.findings_state = ListState::default();
        }
    }

    /// Totals over the shown findings: errors, warnings, notes and new ones.
    pub(crate) fn totals(&self) -> ([usize; 3], usize) {
        let mut counts = [0; 3];
        let mut fresh = 0;
        for row in &self.rows {
            for (total, n) in counts.iter_mut().zip(row.counts) {
                *total += n;
            }
            fresh += row.fresh;
        }
        (counts, fresh)
    }
}

/// Matches `query` against `text` as a subsequence, ignoring case unless the query has
/// capitals. Returns a score, higher for better matches, and the matched byte positions.
/// Matches at word starts, in the file name and in runs score higher; gaps cost a little.
pub(crate) fn fuzzy(query: &str, text: &str) -> Option<(i64, Vec<usize>)> {
    let exact_case = query.chars().any(char::is_uppercase);
    let fold = |c: char| if exact_case { c } else { c.to_ascii_lowercase() };
    let wanted: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).map(fold).collect();
    if wanted.is_empty() {
        return Some((0, Vec::new()));
    }
    // Most texts do not match at all; find out without allocating.
    let mut next = 0;
    for c in text.chars() {
        if next < wanted.len() && fold(c) == wanted[next] {
            next += 1;
        }
    }
    if next < wanted.len() {
        return None;
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let name_start = text.rfind('/').map_or(0, |i| i + 1);
    // Match from the end backwards first to find the tightest window ending at the last
    // possible place, then forwards within it; this prefers matches in the file name.
    let mut end = None;
    let mut k = wanted.len();
    for (j, &(_, c)) in chars.iter().enumerate().rev() {
        if k > 0 && fold(c) == wanted[k - 1] {
            if k == wanted.len() {
                end = Some(j);
            }
            k -= 1;
            if k == 0 {
                break;
            }
        }
    }
    if k > 0 {
        return None;
    }
    let end = end?;
    let mut start = end;
    let mut k = wanted.len();
    while k > 0 {
        if fold(chars[start].1) == wanted[k - 1] {
            k -= 1;
            if k == 0 {
                break;
            }
        }
        start -= 1;
    }
    let mut positions = Vec::with_capacity(wanted.len());
    let mut score: i64 = 0;
    let mut k = 0;
    let mut previous: Option<usize> = None;
    for (j, &(byte, c)) in chars.iter().enumerate().skip(start).take(end + 1 - start) {
        if k < wanted.len() && fold(c) == wanted[k] {
            score += 16;
            let before = j.checked_sub(1).map(|p| chars[p].1);
            let boundary = before.is_none_or(|b| matches!(b, '/' | '_' | '-' | '.' | ' ' | ':'))
                || (c.is_uppercase() && before.is_some_and(char::is_lowercase));
            if boundary {
                score += 12;
            }
            if previous == Some(j.wrapping_sub(1)) {
                score += 10;
            }
            if byte >= name_start {
                score += 4;
            }
            positions.push(byte);
            previous = Some(j);
            k += 1;
        } else {
            score -= 1;
        }
    }
    // Shorter texts win among equal matches.
    score -= i64::try_from(chars.len()).unwrap_or(0) / 8;
    Some((score, positions))
}

#[cfg(test)]
mod tests {
    use super::{Filters, Group, Item, Model, fuzzy};
    use tx0_config::Tier;
    use tx0_diagnostics::{Finding, Severity, Span};
    use tx0_fingerprint::Fingerprint;

    fn item(path: &str, rule: &str, severity: Severity, id: &str) -> Item {
        Item {
            finding: Finding {
                rule: rule.into(),
                severity,
                path: path.into(),
                span: Span::new(0, 1),
                message: "m".into(),
                labels: Vec::new(),
                notes: Vec::new(),
                fix: None,
                identity: Fingerprint::of("test", &id),
            },
            id: id.into(),
            fresh: id.starts_with('n'),
            language: if std::path::Path::new(path).extension().is_some_and(|e| e == "go") {
                "go"
            } else {
                "python"
            },
            tier: Tier::Default,
            appeared: None,
        }
    }

    fn model() -> Model {
        let mut model = Model::default();
        model.replace(vec![
            item("a/main.go", "tx0/go:x", Severity::Error, "a1"),
            item("a/main.go", "tx0/go:y", Severity::Warning, "n2"),
            item("b/util.py", "tx0/python:x", Severity::Note, "a3"),
            item("c/server.go", "tx0/go:x", Severity::Warning, "n4"),
        ]);
        model
    }

    #[test]
    fn rows_by_file_and_by_rule() {
        let mut model = model();
        let labels: Vec<&str> = model.rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["a/main.go", "b/util.py", "c/server.go"]);
        assert_eq!(model.rows[0].counts, [1, 1, 0]);
        model.set_group(Group::Rule);
        let labels: Vec<&str> = model.rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["go:x", "go:y", "python:x"]);
        assert_eq!(model.rows[0].items.len(), 2);
    }

    #[test]
    fn filters_and_search() {
        let mut model = model();
        model.filters = Filters { level: Some(Severity::Warning), only_new: false, query: String::new() };
        model.rebuild();
        assert_eq!(model.shown, 3);
        model.filters.only_new = true;
        model.rebuild();
        assert_eq!(model.shown, 2);
        model.filters = Filters { query: "srv".into(), ..Filters::default() };
        model.rebuild();
        let labels: Vec<&str> = model.rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["c/server.go"]);
    }

    #[test]
    fn the_selection_follows_the_finding() {
        let mut model = model();
        model.rows_state.selected = 2;
        model.findings_state.selected = 0;
        assert_eq!(model.selected_item().unwrap().id, "n4");
        // A finding before it goes away: the selection stays on the same finding.
        let mut items = model.items.clone();
        items.remove(0);
        items.remove(0);
        model.replace(items);
        assert_eq!(model.selected_item().unwrap().id, "n4");
        // The selected finding goes away: the selection stays at its place.
        let items = model.items[..1].to_vec();
        model.replace(items);
        assert_eq!(model.selected_item().unwrap().id, "a3");
    }

    #[test]
    fn stepping_crosses_rows() {
        let mut model = model();
        model.step(true);
        assert_eq!(model.selected_item().unwrap().id, "n2");
        model.step(true);
        assert_eq!(model.selected_item().unwrap().id, "a3");
        model.step(false);
        assert_eq!(model.selected_item().unwrap().id, "n2");
        model.set_group(Group::Rule);
        assert_eq!(model.selected_item().unwrap().id, "n2", "regrouping keeps the finding");
    }

    #[test]
    fn fuzzy_matching() {
        assert!(fuzzy("mgo", "a/main.go").is_some());
        assert!(fuzzy("xyz", "a/main.go").is_none());
        let name = fuzzy("main", "src/main.go").unwrap().0;
        let scattered = fuzzy("main", "src/my/app/init.go").unwrap().0;
        assert!(name > scattered, "{name} > {scattered}");
        assert_eq!(fuzzy("mg", "a/main.go").unwrap().1, [2, 7]);
        assert!(fuzzy("Main", "a/main.go").is_none(), "capitals match exactly");
        tx0_testkit::check("fuzzy matches are subsequences", 1000, |g| {
            let text = g.string_of(0..=20, "ab/c_.D");
            let query = g.string_of(0..=4, "ab/cD");
            if let Some((_, positions)) = fuzzy(&query, &text) {
                assert_eq!(positions.len(), query.chars().count());
                assert!(positions.windows(2).all(|w| w[0] < w[1]));
            }
        });
    }
}
