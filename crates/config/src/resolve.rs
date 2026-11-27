use std::collections::BTreeMap;

use tx0_index::ignore::glob_match;
use tx0_toml::Position;

use crate::{Catalog, Config, Level, ParamValue, RuleInfo, RuleSetting};

/// Why a rule has the level and parameters it has. Reasons are listed in the order they
/// were applied; the last one that set a value decided it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Part of the configured tier, or not.
    Tier {
        rule_tier: crate::Tier,
        configured: crate::Tier,
        at: Option<Position>,
    },
    Preset {
        name: String,
        at: Position,
    },
    /// A line under `[rules]`.
    Rule {
        pattern: String,
        at: Position,
    },
    /// A line in an `[[overrides]]` entry whose paths match the file.
    Override {
        pattern: String,
        at: Position,
        override_at: Position,
    },
    /// The file matches `exclude`.
    Excluded {
        glob: String,
    },
}

/// What applies to one rule in one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effective {
    pub rule: String,
    pub level: Level,
    pub params: BTreeMap<String, ParamValue>,
    pub because: Vec<Reason>,
}

impl Effective {
    #[must_use]
    pub fn enabled(&self) -> bool {
        self.level != Level::Off
    }
}

impl Config {
    /// Whether `path` matches `exclude` and is not analysed at all.
    #[must_use]
    pub fn excludes(&self, path: &str) -> bool {
        self.exclude.iter().any(|glob| matches_path(glob, path))
    }
}

/// Whether `path` matches one of `globs`, written as in `exclude`.
#[must_use]
pub fn matches_any(globs: &[String], path: &str) -> bool {
    globs.iter().any(|glob| matches_path(glob, path))
}

/// The rules that run on `path`, sorted by id. `path` is relative to the root, separated by
/// `/`.
#[must_use]
pub fn resolve(catalog: &Catalog, config: &Config, path: &str) -> Vec<Effective> {
    if config.exclude.iter().any(|glob| matches_path(glob, path)) {
        return Vec::new();
    }
    catalog.rules().map(|rule| decide(catalog, config, path, rule)).filter(Effective::enabled).collect()
}

/// The parts of the configuration that apply to `path`: whether it is excluded, and which
/// `[[overrides]]` entries match it. Paths with the same key resolve to the same rules, so
/// a caller that resolves many paths can resolve each key once.
#[must_use]
pub fn resolve_key(config: &Config, path: &str) -> Vec<bool> {
    let excluded = config.exclude.iter().any(|glob| matches_path(glob, path));
    std::iter::once(excluded)
        .chain(
            config.overrides.iter().map(|o| !excluded && o.paths.iter().any(|glob| matches_path(glob, path))),
        )
        .collect()
}

/// What applies to one rule on `path`, enabled or not, with every reason. This is what
/// `tx0 explain` shows.
#[must_use]
pub fn resolve_rule(catalog: &Catalog, config: &Config, path: &str, rule: &str) -> Option<Effective> {
    let info = catalog.rule(rule)?;
    if let Some(glob) = config.exclude.iter().find(|glob| matches_path(glob, path)) {
        return Some(Effective {
            rule: rule.to_owned(),
            level: Level::Off,
            params: BTreeMap::new(),
            because: vec![Reason::Excluded { glob: glob.clone() }],
        });
    }
    Some(decide(catalog, config, path, info))
}

fn decide(catalog: &Catalog, config: &Config, path: &str, rule: &RuleInfo) -> Effective {
    let mut effective = Effective {
        rule: rule.id.clone(),
        level: if rule.tier <= config.tier { rule.level } else { Level::Off },
        params: rule.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: vec![Reason::Tier { rule_tier: rule.tier, configured: config.tier, at: config.tier_at }],
    };
    for (name, at) in &config.presets {
        if catalog.preset(name).is_some_and(|preset| preset.selects(rule)) {
            if effective.level == Level::Off {
                effective.level = rule.level;
            }
            effective.because.push(Reason::Preset { name: name.clone(), at: *at });
        }
    }
    for setting in ordered(&config.rules, &rule.id) {
        apply(&mut effective, setting);
        effective.because.push(Reason::Rule { pattern: setting.pattern.clone(), at: setting.at });
    }
    for entry in &config.overrides {
        if !entry.paths.iter().any(|glob| matches_path(glob, path)) {
            continue;
        }
        for setting in ordered(&entry.rules, &rule.id) {
            apply(&mut effective, setting);
            effective.because.push(Reason::Override {
                pattern: setting.pattern.clone(),
                at: setting.at,
                override_at: entry.at,
            });
        }
    }
    effective
}

/// Settings that match `rule`: package patterns first, then exact ids, each in file order,
/// so the most specific setting has the last word.
fn ordered<'a>(settings: &'a [RuleSetting], rule: &str) -> impl Iterator<Item = &'a RuleSetting> {
    let matching = || settings.iter().filter(move |s| s.matches(rule));
    matching().filter(|s| !s.is_exact()).chain(matching().filter(|s| s.is_exact()))
}

/// A package pattern changes the level of rules that already run, or turns them off; only an
/// exact id turns on a rule that its tier or presets leave off. Otherwise `"ns/pkg:*" =
/// "note"` would quietly enable every rule of the package.
fn apply(effective: &mut Effective, setting: &RuleSetting) {
    if let Some(level) = setting.setting.level
        && (setting.is_exact() || effective.level != Level::Off || level == Level::Off)
    {
        effective.level = level;
    }
    for (name, value) in &setting.setting.params {
        effective.params.insert(name.clone(), value.clone());
    }
}

/// Globs follow `.gitignore` rules: without a `/` they match a name at any depth, with one
/// they match from the root.
fn matches_path(glob: &str, path: &str) -> bool {
    let glob = glob.strip_prefix('/').unwrap_or(glob);
    if glob.contains('/') {
        glob_match(glob.as_bytes(), path.as_bytes())
    } else {
        path.split('/').any(|part| glob_match(glob.as_bytes(), part.as_bytes()))
    }
}
