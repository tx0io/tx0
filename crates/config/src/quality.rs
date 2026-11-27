//! The tables of `tx0.toml` for duplication, coverage and the conditions of the gate.

use tx0_toml::{Item, Position};

use crate::config::{ConfigError, level, strings, unknown_keys};
use crate::{Level, closest};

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

/// Conditions of the gate on new code (`[gate.new]`) or on the whole tree
/// (`[gate.overall]`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Conditions {
    /// The most findings of each level, and in total.
    pub errors: Option<u64>,
    pub warnings: Option<u64>,
    pub notes: Option<u64>,
    pub findings: Option<u64>,
    /// The largest share of duplicated lines of code, in hundredths of a percent.
    pub duplication: Option<u32>,
    /// The highest complexity of a function.
    pub complexity: Option<u32>,
    /// The smallest share of covered lines, in hundredths of a percent.
    pub coverage: Option<u32>,
    pub at: Option<Position>,
}

impl Conditions {
    /// Whether any condition is set.
    #[must_use]
    pub fn any(&self) -> bool {
        self.errors.is_some()
            || self.warnings.is_some()
            || self.notes.is_some()
            || self.findings.is_some()
            || self.duplication.is_some()
            || self.complexity.is_some()
            || self.coverage.is_some()
    }
}

const CONDITION_KEYS: [&str; 7] =
    ["errors", "warnings", "notes", "findings", "duplication", "complexity", "coverage"];

pub(crate) fn conditions(table: &Item<'_>, name: &str, errors: &mut Vec<ConfigError>) -> Conditions {
    let mut out = Conditions { at: Some(table.position()), ..Conditions::default() };
    let place = format!("[gate.{name}]");
    let entries = match table.entries() {
        Ok(entries) => entries,
        Err(e) => {
            errors.push(e.into());
            return out;
        }
    };
    for (key, item) in entries {
        let result =
            match key {
                "errors" | "warnings" | "notes" | "findings" => count(&item, key, &place).map(|n| {
                    let slot = match key {
                        "errors" => &mut out.errors,
                        "warnings" => &mut out.warnings,
                        "notes" => &mut out.notes,
                        _ => &mut out.findings,
                    };
                    *slot = Some(n);
                }),
                "complexity" => count(&item, key, &place).and_then(|n| {
                    let n = u32::try_from(n)
                        .map_err(|_| ConfigError::at(&item, format!("`{key}` in {place} is too large")))?;
                    out.complexity = Some(n);
                    Ok(())
                }),
                "duplication" => hundredths(&item, key, &place).map(|n| out.duplication = Some(n)),
                "coverage" => hundredths(&item, key, &place).map(|n| out.coverage = Some(n)),
                _ => Err(ConfigError::at(&item, format!("unknown key `{key}`"))
                    .suggest(closest(key, CONDITION_KEYS))),
            };
        if let Err(e) = result {
            errors.push(e);
        }
    }
    out
}

fn count(item: &Item<'_>, key: &str, place: &str) -> Result<u64, ConfigError> {
    let n = item.as_integer()?;
    u64::try_from(n).map_err(|_| ConfigError::at(item, format!("`{key}` in {place} cannot be negative")))
}

/// A percentage in hundredths: `12.5` is 1250.
fn hundredths(item: &Item<'_>, key: &str, place: &str) -> Result<u32, ConfigError> {
    let out_of_range =
        || ConfigError::at(item, format!("`{key}` in {place} must be a percentage from 0 to 100"));
    let value = match item.value() {
        tx0_toml::Value::Integer(n) => n.checked_mul(100).ok_or_else(out_of_range)?,
        tx0_toml::Value::Float(f) if (0.0..=100.0).contains(f) => {
            // In range, so the rounded value fits.
            #[allow(clippy::cast_possible_truncation)]
            let n = (f * 100.0).round() as i64;
            n
        }
        tx0_toml::Value::Float(_) => return Err(out_of_range()),
        other => {
            return Err(ConfigError::at(
                item,
                format!("`{key}` in {place} must be a number, not {}", other.type_name()),
            ));
        }
    };
    u32::try_from(value).ok().filter(|n| *n <= 10_000).ok_or_else(out_of_range)
}
