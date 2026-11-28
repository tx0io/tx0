use std::collections::BTreeMap;

use tx0_index::ignore::glob_match;
use tx0_toml::Position;

use crate::packs::{self, Depth, Pack, Selection};
use crate::{Catalog, Config, DepthRule, Level, Origin, ParamValue, RuleInfo, RuleSetting};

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
    /// Part of the tier of a profile, because `tier` is not set, or not.
    ProfileTier {
        rule_tier: crate::Tier,
        configured: crate::Tier,
        profile: &'static str,
    },
    Preset {
        name: String,
        at: Position,
    },
    /// An entry of `[packs]`, of a profile or of `--use` that chose the tier of the rule's
    /// pack.
    Pack {
        pack: &'static str,
        pattern: String,
        selection: Selection,
        rule_tier: crate::Tier,
        at: Option<Position>,
        origin: Origin,
    },
    /// An entry of `[depth]` that chose the tier of the rules of one depth.
    DepthLevel {
        depth: Depth,
        selection: Selection,
        rule_tier: crate::Tier,
        at: Option<Position>,
        origin: Origin,
    },
    /// The deepest rules that run, from an entry of `[packs]` (with its pattern) or from
    /// `default` in `[depth]`.
    DepthCap {
        rule_depth: Depth,
        cap: Depth,
        pattern: Option<String>,
        at: Option<Position>,
        origin: Origin,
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
    if config.names_packs() {
        catalog
            .rules_with_packs()
            .map(|(rule, pack)| decide(catalog, config, path, rule, Some(pack)))
            .filter(Effective::enabled)
            .collect()
    } else {
        catalog
            .rules()
            .map(|rule| decide(catalog, config, path, rule, None))
            .filter(Effective::enabled)
            .collect()
    }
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
    Some(decide(catalog, config, path, info, config.names_packs().then(|| info.pack())))
}

fn decide(
    catalog: &Catalog,
    config: &Config,
    path: &str,
    rule: &RuleInfo,
    pack: Option<&'static Pack>,
) -> Effective {
    let tier = match config.tier_profile {
        Some(profile) => Reason::ProfileTier { rule_tier: rule.tier, configured: config.tier, profile },
        None => Reason::Tier { rule_tier: rule.tier, configured: config.tier, at: config.tier_at },
    };
    let mut effective = Effective {
        rule: rule.id.clone(),
        level: if rule.tier <= config.tier { rule.level } else { Level::Off },
        params: rule.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: vec![tier],
    };
    for (name, at) in &config.presets {
        if catalog.preset(name).is_some_and(|preset| preset.selects(rule)) {
            if effective.level == Level::Off {
                effective.level = rule.level;
            }
            effective.because.push(Reason::Preset { name: name.clone(), at: *at });
        }
    }
    if let Some(pack) = pack {
        choose_pack(&mut effective, config, rule, pack);
    }
    choose_depth(&mut effective, config, rule, pack);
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

/// The entry of `[packs]` that decides for `pack` among those `wanted`: the command line
/// over `tx0.toml` over a profile, then a pack over a theme over `*`, then the last one.
fn deciding<'a>(
    config: &'a Config,
    pack: &Pack,
    wanted: impl Fn(&crate::PackSetting) -> bool,
) -> Option<&'a crate::PackSetting> {
    config
        .packs
        .iter()
        .enumerate()
        .filter(|(_, s)| wanted(s) && packs::pattern_matches(&s.pattern, pack.id))
        .max_by_key(|(i, s)| (s.origin.rank(), packs::specificity(&s.pattern), *i))
        .map(|(_, s)| s)
}

/// The tier the packs ask for decides whether the rule runs, whatever the tier and presets
/// said.
fn choose_pack(effective: &mut Effective, config: &Config, rule: &RuleInfo, pack: &'static Pack) {
    let Some(setting) = deciding(config, pack, |s| s.selection.is_some()) else { return };
    let Some(selection) = setting.selection else { return };
    effective.level = if selection.includes(rule.tier) { rule.level } else { Level::Off };
    effective.because.push(Reason::Pack {
        pack: pack.id,
        pattern: setting.pattern.clone(),
        selection,
        rule_tier: rule.tier,
        at: setting.at,
        origin: setting.origin.clone(),
    });
}

/// Depth only takes rules away: those of a depth whose tier leaves them out, and those
/// deeper than the deepest that may run.
fn choose_depth(effective: &mut Effective, config: &Config, rule: &RuleInfo, pack: Option<&'static Pack>) {
    if config.depth.is_empty() && pack.is_none() {
        return;
    }
    let level = config
        .depth
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match s.rule {
            DepthRule::Level(depth, selection) if depth == rule.depth => Some((i, s, selection)),
            _ => None,
        })
        .max_by_key(|(i, s, _)| (s.origin.rank(), *i));
    if let Some((_, setting, selection)) = level {
        if !selection.includes(rule.tier) {
            effective.level = Level::Off;
        }
        effective.because.push(Reason::DepthLevel {
            depth: rule.depth,
            selection,
            rule_tier: rule.tier,
            at: setting.at,
            origin: setting.origin.clone(),
        });
    }
    let from_pack = pack.and_then(|pack| deciding(config, pack, |s| s.depth.is_some()));
    let cap = match from_pack {
        Some(setting) => {
            setting.depth.map(|cap| (cap, Some(setting.pattern.clone()), setting.at, &setting.origin))
        }
        None => config
            .depth
            .iter()
            .enumerate()
            .filter_map(|(i, s)| match s.rule {
                DepthRule::Cap(cap) => Some((i, s, cap)),
                DepthRule::Level(..) => None,
            })
            .max_by_key(|(i, s, _)| (s.origin.rank(), *i))
            .map(|(_, s, cap)| (cap, None, s.at, &s.origin)),
    };
    if let Some((cap, pattern, at, origin)) = cap {
        if rule.depth > cap {
            effective.level = Level::Off;
        }
        effective.because.push(Reason::DepthCap {
            rule_depth: rule.depth,
            cap,
            pattern,
            at,
            origin: origin.clone(),
        });
    }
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
