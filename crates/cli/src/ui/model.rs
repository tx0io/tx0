//! The findings as the interface sees them: each with its quality area, rule, file and
//! language as small numbers, so that counting and grouping a hundred thousand findings
//! takes a pass over an array; the filters that apply everywhere; the totals the overview
//! shows; and searches that narrow a long list in slices of a few milliseconds.

use std::collections::HashMap;
use std::time::Instant;

use tx0_config::packs::{PACKS, THEMES};
use tx0_config::{Area, Depth, Tier};
use tx0_diagnostics::{Applicability, Finding, Severity};

/// Names interned as small numbers: rules, files and languages.
#[derive(Debug, Default)]
pub(crate) struct Names {
    names: Vec<String>,
    index: HashMap<String, u32>,
}

impl Names {
    pub(crate) fn intern(&mut self, name: &str) -> u32 {
        if let Some(&i) = self.index.get(name) {
            return i;
        }
        let i = u32::try_from(self.names.len()).unwrap_or(u32::MAX);
        self.names.push(name.to_owned());
        self.index.insert(name.to_owned(), i);
        i
    }

    pub(crate) fn get(&self, name: &str) -> Option<u32> {
        self.index.get(name).copied()
    }

    pub(crate) fn name(&self, i: u32) -> &str {
        self.names.get(i as usize).map_or("", String::as_str)
    }

    pub(crate) fn len(&self) -> usize {
        self.names.len()
    }
}

/// A finding with what the interface needs to show, count and group it.
#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub(crate) finding: Finding,
    pub(crate) id: String,
    /// Not in the baseline or the last recorded check.
    pub(crate) fresh: bool,
    pub(crate) area: Area,
    pub(crate) rule: u32,
    pub(crate) file: u32,
    pub(crate) language: u32,
    pub(crate) tier: Tier,
    /// The position of the rule's pack in [`PACKS`].
    pub(crate) pack: u8,
    pub(crate) depth: Depth,
    /// When the finding appeared while the interface was open, for a brief highlight.
    pub(crate) appeared: Option<Instant>,
}

impl Item {
    pub(crate) fn fix(&self) -> Option<Applicability> {
        self.finding.fix.as_ref().map(|f| f.applicability)
    }

    /// Whether `tx0 fix` can apply the fix: safe ones at once, unsafe ones after asking.
    pub(crate) fn fixable(&self) -> bool {
        matches!(self.fix(), Some(Applicability::Safe | Applicability::Unsafe))
    }
}

/// What counting, grouping and filtering need of a finding, in a few bytes, so that a pass
/// over a hundred thousand of them stays in the processor's cache.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Facts {
    pub(crate) rule: u32,
    pub(crate) file: u32,
    pub(crate) language: u32,
    pub(crate) area: Area,
    pub(crate) severity: Severity,
    pub(crate) tier: Tier,
    pub(crate) pack: u8,
    pub(crate) theme: u8,
    pub(crate) depth: Depth,
    pub(crate) fresh: bool,
    pub(crate) fix: Option<Applicability>,
    /// Whether it appeared while the interface was open.
    pub(crate) appeared: bool,
}

impl Facts {
    fn of(item: &Item) -> Self {
        Self {
            rule: item.rule,
            file: item.file,
            language: item.language,
            area: item.area,
            severity: item.finding.severity,
            tier: item.tier,
            pack: item.pack,
            theme: theme_of(item.pack),
            depth: item.depth,
            fresh: item.fresh,
            fix: item.fix(),
            appeared: item.appeared.is_some(),
        }
    }

    pub(crate) fn fixable(&self) -> bool {
        matches!(self.fix, Some(Applicability::Safe | Applicability::Unsafe))
    }
}

/// The position of the pack `id` in [`PACKS`].
pub(crate) fn pack_index(id: &str) -> u8 {
    PACKS.iter().position(|p| p.id == id).map_or(0, |i| i as u8)
}

/// The position in [`THEMES`] of the theme of the pack at `pack`.
pub(crate) fn theme_of(pack: u8) -> u8 {
    let theme = PACKS.get(pack as usize).map_or("", |p| p.theme());
    THEMES.iter().position(|t| t.name == theme).map_or(0, |i| i as u8)
}

/// The position of the theme `name` in [`THEMES`].
pub(crate) fn theme_index(name: &str) -> Option<u8> {
    THEMES.iter().position(|t| t.name == name).map(|i| i as u8)
}

/// The quality area whose color a theme is shown in.
pub(crate) fn theme_area(theme: u8) -> Area {
    match THEMES.get(theme as usize).map_or("", |t| t.name) {
        "security" => Area::Security,
        "reliability" => Area::Reliability,
        "performance" => Area::Performance,
        _ => Area::Maintainability,
    }
}

/// The name of a theme as a title: `Security`.
pub(crate) fn theme_title(theme: u8) -> String {
    let name = THEMES.get(theme as usize).map_or("", |t| t.name);
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// What findings are grouped by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Area,
    Theme,
    Pack,
    Rule,
    File,
    Language,
    Level,
    Tier,
    Depth,
    Delta,
}

impl Key {
    /// The order `o` cycles through.
    pub(crate) const ALL: [Self; 10] = [
        Self::Rule,
        Self::File,
        Self::Theme,
        Self::Pack,
        Self::Area,
        Self::Language,
        Self::Level,
        Self::Tier,
        Self::Depth,
        Self::Delta,
    ];

    pub(crate) fn next(self) -> Self {
        let i = Self::ALL.iter().position(|k| *k == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub(crate) fn plural(self) -> &'static str {
        match self {
            Self::Area => "Areas",
            Self::Theme => "Themes",
            Self::Pack => "Packs",
            Self::Depth => "Depths",
            Self::Rule => "Rules",
            Self::File => "Files",
            Self::Language => "Languages",
            Self::Level => "Levels",
            Self::Tier => "Tiers",
            Self::Delta => "New and known",
        }
    }

    pub(crate) fn noun(self) -> &'static str {
        match self {
            Self::Area => "area",
            Self::Theme => "theme",
            Self::Pack => "pack",
            Self::Depth => "depth",
            Self::Rule => "rule",
            Self::File => "file",
            Self::Language => "language",
            Self::Level => "level",
            Self::Tier => "tier",
            Self::Delta => "new",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "area" | "areas" => Self::Area,
            "theme" | "themes" => Self::Theme,
            "pack" | "packs" => Self::Pack,
            "depth" | "depths" => Self::Depth,
            "rule" | "rules" => Self::Rule,
            "file" | "files" => Self::File,
            "language" | "languages" | "lang" => Self::Language,
            "level" | "levels" | "severity" => Self::Level,
            "tier" | "tiers" => Self::Tier,
            "new" | "delta" => Self::Delta,
            _ => return None,
        })
    }

    fn value(self, item: &Facts) -> u32 {
        match self {
            Self::Area => area_index(item.area),
            Self::Theme => u32::from(item.theme),
            Self::Pack => u32::from(item.pack),
            Self::Depth => depth_index(item.depth),
            Self::Rule => item.rule,
            Self::File => item.file,
            Self::Language => item.language,
            Self::Level => item.severity as u32,
            Self::Tier => tier_index(item.tier),
            Self::Delta => u32::from(!item.fresh),
        }
    }
}

pub(crate) fn area_index(area: Area) -> u32 {
    Area::ALL.iter().position(|a| *a == area).unwrap_or(0) as u32
}

fn depth_index(depth: Depth) -> u32 {
    Depth::ALL.iter().position(|d| *d == depth).unwrap_or(0) as u32
}

fn tier_index(tier: Tier) -> u32 {
    Tier::ALL.iter().position(|t| *t == tier).unwrap_or(0) as u32
}

/// Which findings a view is about: each part that is set must match.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Scope {
    pub(crate) area: Option<Area>,
    pub(crate) rule: Option<u32>,
    pub(crate) file: Option<u32>,
    pub(crate) language: Option<u32>,
    pub(crate) level: Option<Severity>,
    pub(crate) tier: Option<Tier>,
    pub(crate) theme: Option<u8>,
    pub(crate) pack: Option<u8>,
    pub(crate) depth: Option<Depth>,
    pub(crate) fresh: Option<bool>,
}

impl Scope {
    pub(crate) fn admits(&self, item: &Facts) -> bool {
        self.area.is_none_or(|a| a == item.area)
            && self.rule.is_none_or(|r| r == item.rule)
            && self.file.is_none_or(|f| f == item.file)
            && self.language.is_none_or(|l| l == item.language)
            && self.level.is_none_or(|l| l == item.severity)
            && self.tier.is_none_or(|t| t == item.tier)
            && self.theme.is_none_or(|t| t == item.theme)
            && self.pack.is_none_or(|p| p == item.pack)
            && self.depth.is_none_or(|d| d == item.depth)
            && self.fresh.is_none_or(|f| f == item.fresh)
    }

    /// The scope narrowed to one value of `key`.
    pub(crate) fn with(&self, key: Key, value: u32) -> Self {
        let mut scope = self.clone();
        match key {
            Key::Area => scope.area = Area::ALL.get(value as usize).copied(),
            Key::Theme => scope.theme = u8::try_from(value).ok(),
            Key::Pack => scope.pack = u8::try_from(value).ok(),
            Key::Depth => scope.depth = Depth::ALL.get(value as usize).copied(),
            Key::Rule => scope.rule = Some(value),
            Key::File => scope.file = Some(value),
            Key::Language => scope.language = Some(value),
            Key::Level => scope.level = severity_of(value),
            Key::Tier => scope.tier = Tier::ALL.get(value as usize).copied(),
            Key::Delta => scope.fresh = Some(value == 0),
        }
        scope
    }

    /// Whether the scope fixes `key` already, so grouping by it shows one row.
    pub(crate) fn fixes(&self, key: Key) -> bool {
        match key {
            Key::Area => self.area.is_some() || self.rule.is_some(),
            Key::Theme => self.theme.is_some() || self.pack.is_some() || self.rule.is_some(),
            Key::Pack => self.pack.is_some() || self.rule.is_some(),
            Key::Depth => self.depth.is_some() || self.rule.is_some(),
            Key::Rule => self.rule.is_some(),
            Key::File => self.file.is_some(),
            Key::Language => self.language.is_some() || self.file.is_some(),
            Key::Level => self.level.is_some(),
            Key::Tier => self.tier.is_some() || self.rule.is_some(),
            Key::Delta => self.fresh.is_some(),
        }
    }

    /// The key to group by next when drilling down: within a theme its packs, then rule,
    /// then file, then the findings.
    pub(crate) fn next_key(&self) -> Option<Key> {
        if self.theme.is_some() && !self.fixes(Key::Pack) {
            return Some(Key::Pack);
        }
        [Key::Rule, Key::File].into_iter().find(|k| !self.fixes(*k))
    }
}

pub(crate) fn severity_of(value: u32) -> Option<Severity> {
    match value {
        0 => Some(Severity::Error),
        1 => Some(Severity::Warning),
        2 => Some(Severity::Note),
        _ => None,
    }
}

/// The filters that apply in every view.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Filters {
    /// The lowest level shown; all when `None`.
    pub(crate) level: Option<Severity>,
    pub(crate) only_new: bool,
    pub(crate) only_fixable: bool,
}

impl Filters {
    pub(crate) fn admits(&self, item: &Facts) -> bool {
        self.level.is_none_or(|level| item.severity <= level)
            && (!self.only_new || item.fresh)
            && (!self.only_fixable || item.fixable())
    }

    pub(crate) fn active(&self) -> bool {
        self.level.is_some() || self.only_new || self.only_fixable
    }
}

/// Findings counted by level: errors, warnings, notes.
pub(crate) type Counts = [usize; 3];

/// A row of a grouped list: one value of the key, with its counts.
#[derive(Clone, Debug)]
pub(crate) struct Group {
    pub(crate) value: u32,
    pub(crate) counts: Counts,
    pub(crate) fresh: usize,
    pub(crate) fixable: usize,
    /// The area most of its findings are in, for its color.
    pub(crate) area: Area,
    /// Whether a finding in it appeared a moment ago.
    pub(crate) appeared: Option<Instant>,
}

impl Group {
    pub(crate) fn total(&self) -> usize {
        self.counts.iter().sum()
    }
}

/// The totals the overview shows, over the findings that pass the filters.
#[derive(Clone, Debug, Default)]
pub(crate) struct Stats {
    pub(crate) by_area: [Counts; 4],
    pub(crate) fresh_by_area: [usize; 4],
    pub(crate) fixable_by_area: [usize; 4],
    /// By theme, in the order of [`THEMES`].
    pub(crate) by_theme: Vec<Counts>,
    pub(crate) fresh_by_theme: Vec<usize>,
    pub(crate) fixable_by_theme: Vec<usize>,
    pub(crate) total: usize,
    pub(crate) counts: Counts,
    pub(crate) fresh: usize,
    pub(crate) safe_fixes: usize,
    pub(crate) unsafe_fixes: usize,
    pub(crate) files: usize,
    pub(crate) rules: usize,
    /// Findings that appeared while the interface was open.
    pub(crate) appeared: usize,
    pub(crate) top_rules: Vec<Group>,
    pub(crate) top_files: Vec<Group>,
    /// All findings, before the filters.
    pub(crate) unfiltered: usize,
}

/// How many rows the overview's lists keep.
const TOP: usize = 12;

#[derive(Debug, Default)]
pub(crate) struct Model {
    pub(crate) items: Vec<Item>,
    /// The facts of each item, at the same position.
    pub(crate) facts: Vec<Facts>,
    pub(crate) rules: Names,
    pub(crate) files: Names,
    pub(crate) languages: Names,
    pub(crate) filters: Filters,
    /// Raised whenever the items or the filters change; views rebuild when it differs from
    /// the one they were built for.
    pub(crate) version: u64,
    pub(crate) stats: Stats,
    /// The totals for other filters over the same items, so that turning a filter off
    /// again costs nothing.
    counted: Vec<(Filters, Stats)>,
}

impl Model {
    /// Replaces the items and recounts.
    pub(crate) fn set_items(&mut self, items: Vec<Item>) {
        self.items = items;
        self.facts = self.items.iter().map(Facts::of).collect();
        self.counted.clear();
        self.changed();
    }

    /// Recounts after the items or the filters changed.
    pub(crate) fn changed(&mut self) {
        self.version += 1;
        self.stats = if let Some((_, stats)) = self.counted.iter().find(|(f, _)| *f == self.filters) {
            stats.clone()
        } else {
            let stats = self.count();
            self.counted.push((self.filters.clone(), stats.clone()));
            stats
        };
    }

    fn count(&self) -> Stats {
        let mut stats = Stats {
            unfiltered: self.items.len(),
            by_theme: vec![[0; 3]; THEMES.len()],
            fresh_by_theme: vec![0; THEMES.len()],
            fixable_by_theme: vec![0; THEMES.len()],
            ..Stats::default()
        };
        let mut rule_groups = Groups::new(self.rules.len());
        let mut file_groups = Groups::new(self.files.len());
        for (i, item) in self.facts.iter().enumerate() {
            if !self.filters.admits(item) {
                continue;
            }
            let a = area_index(item.area) as usize;
            let s = item.severity as usize;
            stats.by_area[a][s] += 1;
            stats.counts[s] += 1;
            stats.total += 1;
            stats.fresh += usize::from(item.fresh);
            stats.fresh_by_area[a] += usize::from(item.fresh);
            stats.appeared += usize::from(item.appeared);
            match item.fix {
                Some(Applicability::Safe) => stats.safe_fixes += 1,
                Some(Applicability::Unsafe) => stats.unsafe_fixes += 1,
                _ => {}
            }
            stats.fixable_by_area[a] += usize::from(item.fixable());
            let t = item.theme as usize;
            if t < THEMES.len() {
                stats.by_theme[t][s] += 1;
                stats.fresh_by_theme[t] += usize::from(item.fresh);
                stats.fixable_by_theme[t] += usize::from(item.fixable());
            }
            rule_groups.add(item.rule, item, &self.items[i]);
            file_groups.add(item.file, item, &self.items[i]);
        }
        let top = |groups: Groups| {
            let mut groups = groups.groups;
            let len = groups.len();
            if len > TOP {
                groups.select_nth_unstable_by(TOP, order);
                groups.truncate(TOP);
            }
            groups.sort_unstable_by(order);
            (groups, len)
        };
        (stats.top_rules, stats.rules) = top(rule_groups);
        (stats.top_files, stats.files) = top(file_groups);
        stats
    }

    /// The groups of the findings in `scope` that pass the filters, by `key`: areas in their
    /// order, levels from errors to notes, everything else with the most findings first.
    pub(crate) fn groups(&self, scope: &Scope, key: Key) -> Vec<Group> {
        let size = match key {
            Key::Area | Key::Tier => 4,
            Key::Theme => THEMES.len(),
            Key::Pack => PACKS.len(),
            Key::Rule => self.rules.len(),
            Key::File => self.files.len(),
            Key::Language => self.languages.len(),
            Key::Level | Key::Depth => 3,
            Key::Delta => 2,
        };
        let mut groups = Groups::new(size);
        for (i, item) in self.facts.iter().enumerate() {
            if self.filters.admits(item) && scope.admits(item) {
                groups.add(key.value(item), item, &self.items[i]);
            }
        }
        let mut groups = groups.groups;
        if matches!(key, Key::Rule | Key::File | Key::Language | Key::Pack) {
            groups.sort_unstable_by(order);
        } else {
            groups.sort_unstable_by_key(|g| g.value);
        }
        groups
    }

    /// The findings in `scope` that pass the filters, in output order.
    pub(crate) fn findings(&self, scope: &Scope) -> Vec<u32> {
        let range = match scope.file {
            // Items are sorted by path, so a file's findings are next to each other.
            Some(file) => self.file_range(self.files.name(file)),
            None => 0..self.items.len(),
        };
        range
            .filter(|&i| {
                let item = &self.facts[i];
                self.filters.admits(item) && scope.admits(item)
            })
            .map(|i| i as u32)
            .collect()
    }

    /// The positions of the findings of `path` in the items.
    pub(crate) fn file_range(&self, path: &str) -> std::ops::Range<usize> {
        let start = self.items.partition_point(|i| i.finding.path.as_str() < path);
        let end = start + self.items[start..].partition_point(|i| i.finding.path == path);
        start..end
    }

    /// The label of a value of `key`.
    pub(crate) fn label(&self, key: Key, value: u32) -> String {
        match key {
            Key::Area => Area::ALL.get(value as usize).map_or("", |a| a.title()).to_owned(),
            Key::Theme => theme_title(u8::try_from(value).unwrap_or(u8::MAX)),
            Key::Pack => PACKS.get(value as usize).map_or("", |p| p.id).to_owned(),
            Key::Depth => Depth::ALL.get(value as usize).map_or("", |d| d.as_str()).to_owned(),
            Key::Rule => short_rule(self.rules.name(value)).to_owned(),
            Key::File => self.files.name(value).to_owned(),
            Key::Language => super::words::language_name(self.languages.name(value)),
            Key::Level => severity_of(value).map_or("", |s| super::words::level(s)).to_owned(),
            Key::Tier => Tier::ALL.get(value as usize).map_or("", |t| t.as_str()).to_owned(),
            Key::Delta => if value == 0 { "New" } else { "Known" }.to_owned(),
        }
    }

    /// What a theme, a pack or a depth is about, for the side of a grouped list.
    pub(crate) fn about(key: Key, value: u32) -> Option<String> {
        match key {
            Key::Theme => THEMES.get(value as usize).map(|t| t.description.to_owned()),
            Key::Pack => PACKS.get(value as usize).map(|p| super::words::sentence(p.description)),
            Key::Depth => Depth::ALL.get(value as usize).map(|d| d.description().to_owned()),
            _ => None,
        }
    }

    pub(crate) fn index_of_id(&self, id: &str) -> Option<usize> {
        self.items.iter().position(|i| i.id == id)
    }
}

/// Groups being counted: a slot for each value seen, in the order first seen.
struct Groups {
    slot: Vec<u32>,
    groups: Vec<Group>,
}

impl Groups {
    fn new(values: usize) -> Self {
        Self { slot: vec![u32::MAX; values], groups: Vec::new() }
    }

    fn add(&mut self, value: u32, item: &Facts, full: &Item) {
        let Some(slot) = self.slot.get_mut(value as usize) else { return };
        if *slot == u32::MAX {
            *slot = self.groups.len() as u32;
            self.groups.push(Group {
                value,
                counts: [0; 3],
                fresh: 0,
                fixable: 0,
                area: item.area,
                appeared: None,
            });
        }
        let group = &mut self.groups[*slot as usize];
        group.counts[item.severity as usize] += 1;
        group.fresh += usize::from(item.fresh);
        group.fixable += usize::from(item.fixable());
        if item.appeared && full.appeared > group.appeared {
            group.appeared = full.appeared;
        }
    }
}

/// Most findings first, errors weighing most, then by value for a stable order.
fn order(a: &Group, b: &Group) -> std::cmp::Ordering {
    b.total().cmp(&a.total()).then(b.counts[0].cmp(&a.counts[0])).then(a.value.cmp(&b.value))
}

/// A rule id without the `tx0/` namespace.
pub(crate) fn short_rule(rule: &str) -> &str {
    rule.strip_prefix("tx0/").unwrap_or(rule)
}

/// A search over a list that may be long: the words of the query, the list it searches,
/// and how far it got. [`Search::step`] goes on for a while and stops at a deadline, so that
/// frames keep coming while a hundred thousand findings are searched. A query that extends
/// the previous one searches only the previous matches.
#[derive(Clone, Debug)]
pub(crate) struct Search {
    pub(crate) query: String,
    words: Vec<String>,
    source: Vec<u32>,
    at: usize,
    pub(crate) matched: Vec<u32>,
}

impl Search {
    pub(crate) fn new(query: &str, source: Vec<u32>) -> Self {
        let words = query.split_whitespace().map(str::to_lowercase).collect();
        Self { query: query.to_owned(), words, source, at: 0, matched: Vec::new() }
    }

    /// The search for `query`: narrowing this one when the query extends it and this one
    /// is done, otherwise over `all`.
    pub(crate) fn refine(self, query: &str, all: impl FnOnce() -> Vec<u32>) -> Self {
        let narrows = query.to_lowercase().starts_with(&self.query.to_lowercase());
        if self.done() && narrows && !self.query.trim().is_empty() {
            Self::new(query, self.matched)
        } else {
            Self::new(query, all())
        }
    }

    pub(crate) fn done(&self) -> bool {
        self.at >= self.source.len()
    }

    /// Searches until `deadline` or the end; checks the clock every few hundred items.
    pub(crate) fn step(&mut self, model: &Model, deadline: Instant) {
        while self.at < self.source.len() {
            let end = (self.at + 512).min(self.source.len());
            for &i in &self.source[self.at..end] {
                if self.words.is_empty() || matches_item(&model.items[i as usize], &self.words) {
                    self.matched.push(i);
                }
            }
            self.at = end;
            if Instant::now() >= deadline {
                break;
            }
        }
    }

    /// How much of the list was searched, from 0 to 1.
    pub(crate) fn progress(&self) -> f64 {
        if self.source.is_empty() {
            return 1.0;
        }
        // Lists are far shorter than the 2^52 that f64 counts exactly.
        #[allow(clippy::cast_precision_loss)]
        let share = self.at as f64 / self.source.len() as f64;
        share
    }
}

fn matches_item(item: &Item, words: &[String]) -> bool {
    words.iter().all(|w| {
        contains_folded(&item.finding.path, w)
            || contains_folded(&item.finding.message, w)
            || contains_folded(&item.finding.rule, w)
            || item.id.eq_ignore_ascii_case(w)
    })
}

/// Whether `hay` contains `needle`, which is in lower case, ignoring the case of ASCII.
pub(crate) fn contains_folded(hay: &str, needle: &str) -> bool {
    let (hay, needle) = (hay.as_bytes(), needle.as_bytes());
    if needle.is_empty() {
        return true;
    }
    if needle.len() > hay.len() {
        return false;
    }
    let first = needle[0];
    (0..=hay.len() - needle.len()).any(|i| {
        hay[i].to_ascii_lowercase() == first
            && hay[i..i + needle.len()].iter().zip(needle).all(|(h, n)| h.to_ascii_lowercase() == *n)
    })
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
pub(crate) mod tests {
    use std::time::{Duration, Instant};

    use super::{Filters, Item, Key, Model, Scope, Search, contains_folded, fuzzy};
    use tx0_config::{Area, Tier};
    use tx0_diagnostics::{Finding, Severity, Span};
    use tx0_fingerprint::Fingerprint;

    pub(crate) fn item(model: &mut Model, path: &str, rule: &str, severity: Severity, id: &str) -> Item {
        Item {
            finding: Finding {
                rule: rule.into(),
                severity,
                path: path.into(),
                span: Span::new(0, 1),
                message: format!("message of {id}"),
                labels: Vec::new(),
                notes: Vec::new(),
                fix: None,
                identity: Fingerprint::of("test", &id),
            },
            id: id.into(),
            fresh: id.starts_with('n'),
            area: if rule.contains("sql") { Area::Security } else { Area::Reliability },
            rule: model.rules.intern(rule),
            file: model.files.intern(path),
            language: model.languages.intern("go"),
            tier: Tier::Default,
            pack: super::pack_index(if rule.contains("sql") {
                "security/injection"
            } else {
                "reliability/logic"
            }),
            depth: if rule.contains("sql") { tx0_config::Depth::Deep } else { tx0_config::Depth::Fast },
            appeared: None,
        }
    }

    fn model() -> Model {
        let mut model = Model::default();
        let items = vec![
            item(&mut model, "a/main.go", "tx0/go:x", Severity::Error, "a1"),
            item(&mut model, "a/main.go", "tx0/go:sql", Severity::Warning, "n2"),
            item(&mut model, "b/util.go", "tx0/go:x", Severity::Note, "a3"),
            item(&mut model, "c/server.go", "tx0/go:x", Severity::Warning, "n4"),
        ];
        model.set_items(items);
        model
    }

    #[test]
    fn counts_and_groups() {
        let mut model = model();
        assert_eq!(model.stats.total, 4);
        assert_eq!(model.stats.by_area[0], [0, 1, 0], "security");
        assert_eq!(model.stats.by_area[1], [1, 1, 1], "reliability");
        assert_eq!(model.stats.fresh, 2);
        assert_eq!(model.stats.top_rules[0].total(), 3);
        let rules = model.groups(&Scope::default(), Key::Rule);
        let labels: Vec<String> = rules.iter().map(|g| model.label(Key::Rule, g.value)).collect();
        assert_eq!(labels, ["go:x", "go:sql"]);
        let x = model.rules.get("tx0/go:x").unwrap();
        let files = model.groups(&Scope::default().with(Key::Rule, x), Key::File);
        assert_eq!(files.len(), 3);
        model.filters = Filters { level: Some(Severity::Warning), only_new: true, only_fixable: false };
        model.changed();
        assert_eq!(model.stats.total, 2);
        let file = model.files.get("a/main.go").unwrap();
        assert_eq!(model.findings(&Scope { file: Some(file), ..Scope::default() }), [1]);
        assert_eq!(Scope::default().next_key(), Some(Key::Rule));
        assert_eq!(Scope::default().with(Key::Rule, x).next_key(), Some(Key::File));
    }

    #[test]
    fn searching_in_slices_and_narrowing() {
        let model = model();
        let all: Vec<u32> = (0..4).collect();
        let mut search = Search::new("MAIN", all.clone());
        search.step(&model, Instant::now() + Duration::from_secs(1));
        assert!(search.done());
        assert_eq!(search.matched, [0, 1]);
        let mut narrower = search.refine("main n2", || unreachable!("narrowing reuses the matches"));
        narrower.step(&model, Instant::now() + Duration::from_secs(1));
        assert_eq!(narrower.matched, [1]);
        let wider = narrower.refine("serv", || all.clone());
        assert!(wider.progress() < f64::EPSILON);
        assert!(contains_folded("Hello World", "o w"));
        assert!(!contains_folded("abc", "abcd"));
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
