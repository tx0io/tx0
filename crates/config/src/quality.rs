//! The tables of `tx0.toml` for duplication, coverage and the conditions of the gate.

use tx0_toml::{Item, Position};

use crate::Level;
use crate::config::{ConfigError, level, strings, unknown_keys};

/// How duplicated code is searched for, from `[duplicates]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Duplicates {
    /// The fewest tokens a duplicated run has.
    pub min_tokens: u32,
    /// The fewest lines a duplicated run spans.
    pub min_lines: u32,
    /// Paths not searched, as globs like `exclude`.
    pub exclude: Vec<String>,
    /// The level of `duplicate-code` findings.
    pub level: Level,
    /// Where `[duplicates]` is. Only with the table are duplicates reported as findings.
    pub at: Option<Position>,
}

impl Default for Duplicates {
    fn default() -> Self {
        Self { min_tokens: 100, min_lines: 5, exclude: Vec::new(), level: Level::Warning, at: None }
    }
}

impl Duplicates {
    /// Whether duplicates are reported as findings.
    #[must_use]
    pub fn reported(&self) -> bool {
        self.at.is_some() && self.level != Level::Off
    }
}

const DUPLICATES_KEYS: [&str; 4] = ["min_tokens", "min_lines", "exclude", "level"];

pub(crate) fn duplicates(table: &Item<'_>, errors: &mut Vec<ConfigError>) -> Duplicates {
    let mut out = Duplicates { at: Some(table.position()), ..Duplicates::default() };
    unknown_keys(table, &DUPLICATES_KEYS, errors);
    let mut note = |r: Result<(), ConfigError>| {
        if let Err(e) = r {
            errors.push(e);
        }
    };
    for (key, slot, least) in [("min_tokens", &mut out.min_tokens, 10), ("min_lines", &mut out.min_lines, 1)]
    {
        if let Ok(Some(item)) = table.optional(key) {
            note(item.as_integer().map_err(ConfigError::from).and_then(|n| {
                let n = u32::try_from(n).ok().filter(|n| *n >= least).ok_or_else(|| {
                    ConfigError::at(&item, format!("`{key}` in [duplicates] must be at least {least}"))
                })?;
                *slot = n;
                Ok(())
            }));
        }
    }
    if let Ok(Some(item)) = table.optional("exclude") {
        note(strings(&item).map(|list| out.exclude = list.into_iter().map(|(s, _)| s).collect()));
    }
    if let Ok(Some(item)) = table.optional("level") {
        note(level(&item).map(|l| out.level = l));
    }
    out
}

/// Coverage reports to read, from `[coverage]`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoverageReports {
    /// Paths of lcov, Cobertura or `JaCoCo` reports, relative to the root.
    pub reports: Vec<String>,
    pub at: Option<Position>,
}

pub(crate) fn coverage(table: &Item<'_>, errors: &mut Vec<ConfigError>) -> CoverageReports {
    let mut out = CoverageReports { at: Some(table.position()), ..CoverageReports::default() };
    unknown_keys(table, &["reports"], errors);
    if let Ok(Some(item)) = table.optional("reports") {
        match strings(&item) {
            Ok(list) => out.reports = list.into_iter().map(|(s, _)| s).collect(),
            Err(e) => errors.push(e),
        }
    }
    out
}
