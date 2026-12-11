use std::collections::BTreeMap;
use std::fmt;

use tx0_toml::{Document, Item, Position, Value};

use crate::packs::{self, Depth, Selection};
use crate::{Catalog, Conditions, CoverageReports, Duplicates, ParamValue, Server, Tier, closest};

/// How a finding is reported, or that the rule does not run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Off,
    Note,
    Warning,
    Error,
}

impl Level {
    const NAMES: [&'static str; 4] = ["off", "note", "warning", "error"];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Note => "note",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [Self::Off, Self::Note, Self::Warning, Self::Error].into_iter().find(|l| l.as_str() == text)
    }
}

/// What the configuration says about rules matching a pattern.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Setting {
    pub level: Option<Level>,
    pub params: BTreeMap<String, ParamValue>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleSetting {
    /// A rule id, or `namespace/package:*` for every rule of a package.
    pub pattern: String,
    pub setting: Setting,
    pub at: Position,
}

impl RuleSetting {
    #[must_use]
    pub fn matches(&self, rule: &str) -> bool {
        match self.pattern.strip_suffix('*') {
            Some(prefix) => rule.starts_with(prefix),
            None => self.pattern == rule,
        }
    }

    /// Exact ids win over package patterns.
    pub(crate) fn is_exact(&self) -> bool {
        !self.pattern.ends_with('*')
    }
}

/// Settings that apply to some paths only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Override {
    pub paths: Vec<String>,
    pub rules: Vec<RuleSetting>,
    pub at: Position,
}

/// The most findings a check may report and still pass, by level and in total. Without a
/// `[gate]` table, any finding fails the check.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gate {
    pub errors: Option<u64>,
    pub warnings: Option<u64>,
    pub notes: Option<u64>,
    pub findings: Option<u64>,
    /// Where `[gate]` is, if it is there.
    pub at: Option<Position>,
    /// Conditions on new code, from `[gate.new]`, for `tx0 gate`.
    pub new: Conditions,
    /// Conditions on the whole tree, from `[gate.overall]`, for `tx0 gate`.
    pub overall: Conditions,
}

impl Gate {
    /// The conditions that counts of reported findings break, such as `errors 2 > 0`.
    #[must_use]
    pub fn failures(&self, errors: usize, warnings: usize, notes: usize) -> Vec<String> {
        let total = errors + warnings + notes;
        let limits = if self.at.is_none() {
            [("findings", Some(0), total), ("errors", None, 0), ("warnings", None, 0), ("notes", None, 0)]
        } else {
            [
                ("errors", self.errors, errors),
                ("warnings", self.warnings, warnings),
                ("notes", self.notes, notes),
                ("findings", self.findings, total),
            ]
        };
        limits
            .into_iter()
            .filter_map(|(name, limit, count)| {
                let limit = limit?;
                (count as u64 > limit).then(|| format!("{name} {count} > {limit}"))
            })
            .collect()
    }
}

/// Where a pack or depth setting comes from. Settings of the command line win over those
/// of `tx0.toml`, which win over those of a profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    Profile(&'static str),
    /// The security packs that the checks of an agent's own changes add, see
    /// [`Config::add_agent_hints`].
    Agent,
    File,
    Command,
}

impl Origin {
    pub(crate) const fn rank(&self) -> u8 {
        match self {
            Self::Profile(_) | Self::Agent => 0,
            Self::File => 1,
            Self::Command => 2,
        }
    }
}

/// An entry of `[packs]`: which tier of the packs a pattern names runs, and how deep their
/// rules may look. Either may be left to other entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackSetting {
    /// `*`, `theme/*` or a pack id.
    pub pattern: String,
    pub selection: Option<Selection>,
    /// The deepest rules of the packs that run.
    pub depth: Option<Depth>,
    pub at: Option<Position>,
    pub origin: Origin,
}

/// What an entry of `[depth]` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepthRule {
    /// `default = "project"`: rules deeper than this do not run, unless a pack says.
    Cap(Depth),
    /// `deep = "default"`: rules of this depth run up to this tier, or not at all.
    Level(Depth, Selection),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepthSetting {
    pub rule: DepthRule,
    pub at: Option<Position>,
    pub origin: Origin,
}

/// The content of `tx0.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub tier: Tier,
    pub tier_at: Option<Position>,
    /// The profile whose tier is in force because `tier` is not set.
    pub tier_profile: Option<&'static str>,
    pub presets: Vec<(String, Position)>,
    /// The profile in force, from `profile` or the command line.
    pub profile: Option<(&'static str, Option<Position>)>,
    /// `profile` in `[hook]`: the profile `tx0 hook` uses in place of `profile`, or `none`
    /// for no profile there. Only the hook applies it.
    pub hook_profile: Option<(&'static str, Position)>,
    /// `security-hints` in `[hook]`, where it is set: whether the checks of an agent's own
    /// changes add the security packs at tier recommended (see [`Config::add_agent_hints`]).
    pub hook_security_hints: Option<(bool, Position)>,
    /// `[packs]`, with the entries of the profile and the command line.
    pub packs: Vec<PackSetting>,
    /// `[depth]`, with the entries of the profile and the command line.
    pub depth: Vec<DepthSetting>,
    /// Paths that are not analysed at all, as globs relative to the root.
    pub exclude: Vec<String>,
    pub baseline: Option<String>,
    /// Limits on what a check may report, from `[gate]`.
    pub gate: Gate,
    /// How duplicated code is searched for, from `[duplicates]`.
    pub duplicates: Duplicates,
    /// Coverage reports, from `[coverage]`.
    pub coverage: CoverageReports,
    /// The tx0 server reports are pushed to, from `[server]`.
    pub server: Server,
    pub rules: Vec<RuleSetting>,
    pub overrides: Vec<Override>,
    /// The dialect of each language family that has several, such as `sql`, from a
    /// table of that name: `[sql] dialect = "postgresql"`. Names are canonical.
    pub dialects: BTreeMap<String, String>,
    /// `update_check`: whether the commands a person runs in a terminal look for a newer
    /// version of tx0 once a day. Read by the command line before the configuration is.
    pub update_check: Option<bool>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            tier: Tier::Default,
            tier_at: None,
            tier_profile: None,
            presets: Vec::new(),
            profile: None,
            hook_profile: None,
            hook_security_hints: None,
            packs: Vec::new(),
            depth: Vec::new(),
            exclude: Vec::new(),
            baseline: None,
            gate: Gate::default(),
            duplicates: Duplicates::default(),
            coverage: CoverageReports::default(),
            server: Server::default(),
            rules: Vec::new(),
            overrides: Vec::new(),
            dialects: BTreeMap::new(),
            update_check: None,
        }
    }
}

/// A problem in `tx0.toml`, with where it is and, for likely typos, what was probably meant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError {
    pub message: String,
    pub at: Option<Position>,
    pub suggestion: Option<String>,
}

impl ConfigError {
    fn new(message: impl Into<String>, at: Option<Position>) -> Self {
        Self { message: message.into(), at, suggestion: None }
    }

    pub(crate) fn at(item: &Item<'_>, message: impl Into<String>) -> Self {
        Self::new(message, Some(item.position()))
    }

    pub(crate) fn suggest(mut self, suggestion: Option<&str>) -> Self {
        self.suggestion = suggestion.map(str::to_owned);
        self
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)?;
        if let Some(at) = self.at {
            write!(f, " at {at}")?;
        }
        if let Some(suggestion) = &self.suggestion {
            write!(f, "; did you mean `{suggestion}`?")?;
        }
        Ok(())
    }
}

impl From<tx0_toml::Error> for ConfigError {
    fn from(error: tx0_toml::Error) -> Self {
        Self::new(error.message(), error.position())
    }
}

const TOP_LEVEL: [&str; 16] = [
    "tier",
    "profile",
    "hook",
    "presets",
    "packs",
    "depth",
    "exclude",
    "baseline",
    "gate",
    "duplicates",
    "coverage",
    "server",
    "rules",
    "overrides",
    "sql",
    "update_check",
];

/// The dialects of SQL, each with the other names it is known by.
const SQL_DIALECTS: [(&str, &[&str]); 6] = [
    ("ansi", &["sql", "standard"]),
    ("postgresql", &["postgres", "pgsql", "plpgsql"]),
    ("mysql", &["mariadb"]),
    ("sqlite", &["sqlite3"]),
    ("tsql", &["t-sql", "mssql", "sqlserver", "sql-server"]),
    ("plsql", &["pl/sql", "oracle"]),
];
const GATE_KEYS: [&str; 6] = ["errors", "warnings", "notes", "findings", "new", "overall"];
const OVERRIDE_KEYS: [&str; 2] = ["paths", "rules"];
const HOOK_KEYS: [&str; 2] = ["profile", "security-hints"];

/// The rules of a tier above default that the checks of an agent's own changes add to the
/// security packs (see [`Config::add_agent_hints`]), with the pack of each: each finds a
/// narrow pattern and was right on nearly every judged finding on real code.
pub const AGENT_HINT_RULES: &[(&str, &str)] = &[
    ("tx0/ts:nosql-operator-from-request", "security/injection"),
    ("tx0/ts:mass-assignment-from-request-body", "security/authn-authz"),
    ("tx0/ts:jwt-decoded-without-verify", "security/crypto"),
    ("tx0/ts:redirect-to-page-url-value", "security/open-redirect"),
    ("tx0/ts:token-expiry-ignored", "security/authn-authz"),
    ("tx0/ts:password-in-token-payload", "security/sensitive-data"),
    ("tx0/ts:cors-reflects-origin-with-credentials", "security/configuration"),
    ("tx0/ts:electron-unsafe-web-preferences", "security/configuration"),
    ("tx0/python:jwt-none-algorithm", "security/crypto"),
    ("tx0/python:token-expiry-ignored", "security/authn-authz"),
    ("tx0/python:django-pickle-sessions", "security/deserialization"),
    ("tx0/python:digest-compared-with-equals", "security/crypto"),
    ("tx0/c:loop-past-array-end", "reliability/memory-safety"),
    ("tx0/rust:zip-entry-path-traversal", "security/path-traversal"),
    // The one open-redirect rule precise on real code: 10 of 11 judged findings were real.
    ("tx0/php:redirect-from-request", "security/open-redirect"),
    // Reliability rules of tier recommended that were right on real code: 26 of 26 judged
    // findings real for the dropped promise, 28 of 30 for the unchecked rows error.
    ("tx0/ts:unawaited-async-call", "reliability/concurrency"),
    ("tx0/go:rows-error-unchecked", "reliability/resources"),
];

impl Config {
    /// Reads `tx0.toml`. Every problem is reported, not only the first.
    ///
    /// # Errors
    ///
    /// With all problems found: syntax errors, unknown keys and values of the wrong form.
    pub fn parse(text: &str) -> Result<Self, Vec<ConfigError>> {
        let document = tx0_toml::parse(text).map_err(|e| vec![ConfigError::from(e)])?;
        let mut errors = Vec::new();
        let config = read(&document, &mut errors);
        if errors.is_empty() { Ok(config) } else { Err(errors) }
    }

    /// Runs the rules of `tier`, whatever the file says, as `--tier` asks.
    pub fn override_tier(&mut self, tier: Tier) {
        self.tier = tier;
        self.tier_at = None;
        self.tier_profile = None;
    }

    /// Whether the configuration names presets or rules, which [`Config::check`] checks
    /// against the catalog; without, there is nothing to check.
    #[must_use]
    pub fn names_rules(&self) -> bool {
        !self.presets.is_empty()
            || !self.rules.is_empty()
            || self.overrides.iter().any(|o| !o.rules.is_empty())
    }

    /// Checks the configuration against the installed rules: unknown rules, presets and
    /// parameters, and parameters of the wrong type.
    #[must_use]
    pub fn check(&self, catalog: &Catalog) -> Vec<ConfigError> {
        let mut errors = Vec::new();
        for (name, at) in &self.presets {
            if catalog.preset(name).is_none() {
                let suggestion = closest(name, catalog.presets().map(|p| p.name.as_str()));
                errors.push(
                    ConfigError::new(format!("unknown preset `{name}`"), Some(*at)).suggest(suggestion),
                );
            }
        }
        let settings = self.rules.iter().chain(self.overrides.iter().flat_map(|o| &o.rules));
        for setting in settings {
            let matched: Vec<&crate::RuleInfo> = catalog.rules().filter(|r| setting.matches(&r.id)).collect();
            if matched.is_empty() {
                let suggestion = closest(&setting.pattern, catalog.rules().map(|r| r.id.as_str()));
                let message = format!("`{}` matches no installed rule", setting.pattern);
                errors.push(ConfigError::new(message, Some(setting.at)).suggest(suggestion));
                continue;
            }
            for (name, value) in &setting.setting.params {
                let known: Vec<&crate::Param> =
                    matched.iter().flat_map(|r| &r.params).filter(|p| p.name == *name).collect();
                match known.first() {
                    None => {
                        let names = matched.iter().flat_map(|r| &r.params).map(|p| p.name.as_str());
                        let message = format!("`{}` has no parameter `{name}`", setting.pattern);
                        errors
                            .push(ConfigError::new(message, Some(setting.at)).suggest(closest(name, names)));
                    }
                    Some(param) if param.default.kind() != value.kind() => {
                        let message = format!(
                            "parameter `{name}` of `{}` is a {}, not a {}",
                            setting.pattern,
                            param.default.kind(),
                            value.kind()
                        );
                        errors.push(ConfigError::new(message, Some(setting.at)));
                    }
                    Some(_) => {}
                }
            }
        }
        errors
    }
}

pub(crate) fn unknown_keys(table: &Item<'_>, allowed: &[&str], errors: &mut Vec<ConfigError>) {
    let Ok(entries) = table.entries() else { return };
    for (key, item) in entries {
        if !allowed.contains(&key) {
            let suggestion = closest(key, allowed.iter().copied());
            errors.push(ConfigError::at(&item, format!("unknown key `{key}`")).suggest(suggestion));
        }
    }
}

fn read(document: &Document, errors: &mut Vec<ConfigError>) -> Config {
    let root = document.root();
    unknown_keys(&root, &TOP_LEVEL, errors);
    let mut config = Config::default();
    let mut note = |r: Result<(), ConfigError>| {
        if let Err(e) = r {
            errors.push(e);
        }
    };

    if let Ok(Some(item)) = root.optional("tier") {
        note(item.as_str().map_err(ConfigError::from).and_then(|name| {
            config.tier = Tier::parse(name).ok_or_else(|| {
                let names = Tier::ALL.map(Tier::as_str);
                ConfigError::at(&item, format!("unknown tier `{name}`, expected one of {}", names.join(", ")))
                    .suggest(closest(name, names))
            })?;
            config.tier_at = Some(item.position());
            Ok(())
        }));
    }
    if let Ok(Some(item)) = root.optional("presets") {
        note(strings(&item).map(|list| config.presets = list));
    }
    if let Ok(Some(item)) = root.optional("exclude") {
        note(strings(&item).map(|list| config.exclude = list.into_iter().map(|(s, _)| s).collect()));
    }
    if let Ok(Some(item)) = root.optional("baseline") {
        note(item.as_str().map(|s| config.baseline = Some(s.to_owned())).map_err(ConfigError::from));
    }
    if let Ok(Some(item)) = root.optional("update_check") {
        note(item.as_bool().map(|b| config.update_check = Some(b)).map_err(ConfigError::from));
    }
    if let Ok(Some(item)) = root.optional("packs") {
        config.packs = pack_settings(&item, errors);
    }
    if let Ok(Some(item)) = root.optional("depth") {
        config.depth = depth_settings(&item, errors);
    }
    if let Ok(Some(item)) = root.optional("profile") {
        let used = item.as_str().map_err(ConfigError::from).and_then(|name| {
            config.use_profile(name, Some(item.position())).map_err(|e| profile_error(&item, name, e))
        });
        errors.extend(used.err());
    }
    if let Ok(Some(table)) = root.optional("hook") {
        config.hook_profile = hook_profile(&table, errors);
        config.hook_security_hints = hook_security_hints(&table, errors);
    }
    if let Ok(Some(item)) = root.optional("gate") {
        config.gate = gate(&item, errors);
    }
    if let Ok(Some(item)) = root.optional("duplicates") {
        config.duplicates = crate::quality::duplicates(&item, errors);
    }
    if let Ok(Some(item)) = root.optional("coverage") {
        config.coverage = crate::quality::coverage(&item, errors);
    }
    if let Ok(Some(item)) = root.optional("server") {
        config.server = crate::server::server(&item, errors);
    }
    if let Ok(Some(item)) = root.optional("rules") {
        config.rules = rule_settings(&item, errors);
    }
    if let Ok(Some(item)) = root.optional("overrides") {
        match item.items() {
            Ok(items) => {
                for entry in items {
                    unknown_keys(&entry, &OVERRIDE_KEYS, errors);
                    let paths = match entry.get("paths") {
                        Ok(paths) => strings(&paths).map_or_else(
                            |e| {
                                errors.push(e);
                                Vec::new()
                            },
                            |list| list.into_iter().map(|(s, _)| s).collect(),
                        ),
                        Err(e) => {
                            errors.push(e.into());
                            Vec::new()
                        }
                    };
                    let rules = match entry.optional("rules") {
                        Ok(Some(rules)) => rule_settings(&rules, errors),
                        Ok(None) => Vec::new(),
                        Err(e) => {
                            errors.push(e.into());
                            Vec::new()
                        }
                    };
                    config.overrides.push(Override { paths, rules, at: entry.position() });
                }
            }
            Err(e) => errors.push(e.into()),
        }
    }
    if let Ok(Some(item)) = root.optional("sql")
        && let Some(dialect) = sql_dialect(&item, errors)
    {
        config.dialects.insert("sql".to_owned(), dialect);
    }
    config
}

/// The entries of `[packs]`: a pattern with a tier or `off`, or with a table of `tier`
/// and `depth`.
fn pack_settings(table: &Item<'_>, errors: &mut Vec<ConfigError>) -> Vec<PackSetting> {
    let entries = match table.entries() {
        Ok(entries) => entries,
        Err(e) => {
            errors.push(e.into());
            return Vec::new();
        }
    };
    let mut out = Vec::new();
    for (key, item) in entries {
        let pattern = match normalize_pattern(key) {
            Ok(pattern) => pattern,
            Err(message) => {
                let names = packs::PACKS.iter().map(|p| p.id).chain(packs::THEMES.iter().map(|t| t.name));
                errors.push(ConfigError::at(&item, message).suggest(closest(key, names)));
                continue;
            }
        };
        let mut setting = PackSetting {
            pattern,
            selection: None,
            depth: None,
            at: Some(item.position()),
            origin: Origin::File,
        };
        let result = if item.value().as_str().is_some() {
            selection(&item).map(|s| setting.selection = Some(s))
        } else {
            item.entries().map_err(ConfigError::from).and_then(|fields| {
                for (field, value) in fields {
                    match field {
                        "tier" => setting.selection = Some(selection(&value)?),
                        "depth" => setting.depth = Some(depth(&value)?),
                        other => {
                            return Err(ConfigError::at(&value, format!("unknown key `{other}`"))
                                .suggest(closest(other, ["tier", "depth"])));
                        }
                    }
                }
                Ok(())
            })
        };
        match result {
            Ok(()) => out.push(setting),
            Err(e) => errors.push(e),
        }
    }
    out
}

use packs::normalize_pattern;

/// The entries of `[depth]`: `default` with a depth, or a depth with a tier or `off`.
fn depth_settings(table: &Item<'_>, errors: &mut Vec<ConfigError>) -> Vec<DepthSetting> {
    let entries = match table.entries() {
        Ok(entries) => entries,
        Err(e) => {
            errors.push(e.into());
            return Vec::new();
        }
    };
    let mut out = Vec::new();
    for (key, item) in entries {
        let rule = if key == "default" {
            depth(&item).map(DepthRule::Cap)
        } else if let Some(d) = Depth::parse(key) {
            selection(&item).map(|s| DepthRule::Level(d, s))
        } else {
            Err(ConfigError::at(&item, format!("unknown key `{key}`"))
                .suggest(closest(key, ["default", "fast", "project", "deep"])))
        };
        match rule {
            Ok(rule) => out.push(DepthSetting { rule, at: Some(item.position()), origin: Origin::File }),
            Err(e) => errors.push(e),
        }
    }
    out
}

fn selection(item: &Item<'_>) -> Result<Selection, ConfigError> {
    let name = item.as_str()?;
    Selection::parse(name).ok_or_else(|| {
        ConfigError::at(
            item,
            format!("unknown tier `{name}`, expected one of {}", Selection::NAMES.join(", ")),
        )
        .suggest(closest(name, Selection::NAMES))
    })
}

fn depth(item: &Item<'_>) -> Result<Depth, ConfigError> {
    let name = item.as_str()?;
    Depth::parse(name).ok_or_else(|| {
        let names = Depth::ALL.map(Depth::as_str);
        ConfigError::at(item, format!("unknown depth `{name}`, expected one of {}", names.join(", ")))
            .suggest(closest(name, names))
    })
}

/// `profile` of `[hook]`, checked.
fn hook_profile(table: &Item<'_>, errors: &mut Vec<ConfigError>) -> Option<(&'static str, Position)> {
    unknown_keys(table, &HOOK_KEYS, errors);
    let item = table.optional("profile").ok().flatten()?;
    let named = item
        .as_str()
        .map_err(ConfigError::from)
        .and_then(|name| profile_name(name).ok_or_else(|| profile_error(&item, name, unknown_profile(name))));
    named.map(|name| (name, item.position())).map_err(|e| errors.push(e)).ok()
}

/// `security-hints` of `[hook]`, checked.
fn hook_security_hints(table: &Item<'_>, errors: &mut Vec<ConfigError>) -> Option<(bool, Position)> {
    let item = table.optional("security-hints").ok().flatten()?;
    item.as_bool().map(|on| (on, item.position())).map_err(|e| errors.push(ConfigError::from(e))).ok()
}

/// The name that stands for no profile, in `profile`, `[hook]` and `--profile`.
pub const NO_PROFILE: &str = "none";

/// `name` as the static name of a profile, or of no profile.
fn profile_name(name: &str) -> Option<&'static str> {
    if name == NO_PROFILE {
        return Some(NO_PROFILE);
    }
    packs::profile_named(name).map(|p| p.name)
}

fn unknown_profile(name: &str) -> String {
    let names: Vec<&str> = packs::PROFILES.iter().map(|p| p.name).collect();
    format!("unknown profile `{name}`, expected one of {} or {NO_PROFILE}", names.join(", "))
}

fn profile_error(item: &Item<'_>, name: &str, message: String) -> ConfigError {
    let names = packs::PROFILES.iter().map(|p| p.name).chain([NO_PROFILE]);
    ConfigError::at(item, message).suggest(closest(name, names))
}

impl Config {
    /// Puts the profile `name` in force in place of the one before: its packs and depth
    /// below those of `tx0.toml`, and its tier when `tier` is not set.
    ///
    /// # Errors
    ///
    /// When there is no such profile.
    pub fn use_profile(&mut self, name: &str, at: Option<Position>) -> Result<(), String> {
        if name == NO_PROFILE {
            self.clear_profile();
            return Ok(());
        }
        let profile = packs::profile_named(name).ok_or_else(|| unknown_profile(name))?;
        self.clear_profile();
        let origin = Origin::Profile(profile.name);
        for (pattern, selection, depth) in profile.packs {
            self.packs.push(PackSetting {
                pattern: (*pattern).to_owned(),
                selection: *selection,
                depth: *depth,
                at,
                origin: origin.clone(),
            });
        }
        if let Some(depth) = profile.depth {
            self.depth.push(DepthSetting { rule: DepthRule::Cap(depth), at, origin: origin.clone() });
        }
        if let (Some(tier), None) = (profile.tier, self.tier_at) {
            self.tier = tier;
            self.tier_profile = Some(profile.name);
        }
        self.profile = Some((profile.name, at));
        Ok(())
    }

    /// Whether the checks of an agent's own changes add the security packs: unless
    /// `[hook] security-hints = false`, and only where the configuration leaves them at the
    /// default tier with no profile, so that they add rules and never take any away.
    #[must_use]
    pub fn agent_hints_apply(&self) -> bool {
        self.hook_security_hints.is_none_or(|(on, _)| on)
            && self.profile.is_none()
            && self.tier == Tier::Default
    }

    /// Adds what the checks of an agent's own changes run beyond the configuration: the
    /// hook, the tool server's `check_changed` and `tx0 check --hints`.
    /// Every security pack but `security/open-redirect` runs at tier recommended, with
    /// the rules that follow values within the checked files. Their findings are hints:
    /// their certainty is medium, so they do not block. Entries of `tx0.toml` and the
    /// command line win over these.
    pub fn add_agent_hints(&mut self) {
        if !self.agent_hints_apply() {
            return;
        }
        for pack in
            packs::PACKS.iter().filter(|p| p.theme() == "security" && p.id != "security/open-redirect")
        {
            self.packs.push(PackSetting {
                pattern: pack.id.to_owned(),
                selection: Some(Selection::Tier(Tier::Recommended)),
                depth: Some(Depth::Deep),
                at: None,
                origin: Origin::Agent,
            });
        }
        // Rules of a higher tier whose findings are narrow enough to show, measured to add no
        // hint on ordinary code. A line of `[rules]` for one of them has the last word.
        let narrow: Vec<RuleSetting> = AGENT_HINT_RULES
            .iter()
            .filter(|(id, pack)| !self.rules.iter().any(|s| s.matches(id)) && !self.pack_turned_off(pack))
            .map(|(id, _)| RuleSetting {
                pattern: (*id).to_owned(),
                setting: Setting { level: Some(Level::Warning), params: BTreeMap::new() },
                at: Position { line: 0, column: 0 },
            })
            .collect();
        self.rules.splice(0..0, narrow);
    }

    /// Whether `[packs]` of `tx0.toml` turns `pack` off: its most specific entry for the pack
    /// says `off`.
    fn pack_turned_off(&self, pack: &str) -> bool {
        self.packs
            .iter()
            .enumerate()
            .filter(|(_, s)| s.origin == Origin::File && s.selection.is_some())
            .filter(|(_, s)| packs::pattern_matches(&s.pattern, pack))
            .max_by_key(|(i, s)| (packs::specificity(&s.pattern), *i))
            .is_some_and(|(_, s)| s.selection == Some(Selection::Off))
    }

    /// Takes the profile in force away, with its packs, depth and tier.
    pub fn clear_profile(&mut self) {
        self.packs.retain(|s| !matches!(s.origin, Origin::Profile(_)));
        self.depth.retain(|s| !matches!(s.origin, Origin::Profile(_)));
        if self.tier_profile.is_some() {
            self.tier = Tier::Default;
            self.tier_profile = None;
        }
        self.profile = None;
    }

    /// Adds the entries of `--use`, which win over `tx0.toml`: items separated by commas,
    /// each `PACKS:TIER`, `PACKS:TIER:DEPTH` or `PACKS:DEPTH` for packs (`*`, a theme, a
    /// theme with `/*` or a pack), `DEPTH:TIER` for the rules of a depth, and
    /// `depth:DEPTH` for the deepest rules that run.
    ///
    /// # Errors
    ///
    /// For an item that is none of these, saying why.
    pub fn apply_uses(&mut self, text: &str) -> Result<(), String> {
        for item in text.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let parts: Vec<&str> = item.split(':').map(str::trim).collect();
            let bad = || {
                format!(
                    "`{item}` is not PACKS:TIER[:DEPTH], DEPTH:TIER or depth:DEPTH, such as \
                     security:all, style:off, security/injection:all:deep, deep:off or depth:project"
                )
            };
            match parts.as_slice() {
                ["depth", d] => {
                    let d = Depth::parse(d).ok_or_else(bad)?;
                    self.depth.push(DepthSetting {
                        rule: DepthRule::Cap(d),
                        at: None,
                        origin: Origin::Command,
                    });
                }
                [d, level] if Depth::parse(d).is_some() => {
                    let d = Depth::parse(d).ok_or_else(bad)?;
                    let s = Selection::parse(level).ok_or_else(bad)?;
                    self.depth.push(DepthSetting {
                        rule: DepthRule::Level(d, s),
                        at: None,
                        origin: Origin::Command,
                    });
                }
                [pattern, rest @ ..] if !rest.is_empty() && rest.len() <= 2 => {
                    let pattern = normalize_pattern(pattern)?;
                    let mut setting = PackSetting {
                        pattern,
                        selection: None,
                        depth: None,
                        at: None,
                        origin: Origin::Command,
                    };
                    for part in rest {
                        if let Some(s) = Selection::parse(part).filter(|_| setting.selection.is_none()) {
                            setting.selection = Some(s);
                        } else if let Some(d) = Depth::parse(part).filter(|_| setting.depth.is_none()) {
                            setting.depth = Some(d);
                        } else {
                            return Err(bad());
                        }
                    }
                    self.packs.push(setting);
                }
                _ => return Err(bad()),
            }
        }
        Ok(())
    }

    /// Whether resolving needs the pack of each rule.
    pub(crate) fn names_packs(&self) -> bool {
        !self.packs.is_empty()
    }
}

/// The canonical name of the dialect in `[sql]`, if it names a known one.
fn sql_dialect(table: &Item<'_>, errors: &mut Vec<ConfigError>) -> Option<String> {
    unknown_keys(table, &["dialect"], errors);
    let item = table.optional("dialect").ok().flatten()?;
    let name = match item.as_str() {
        Ok(name) => name,
        Err(e) => {
            errors.push(e.into());
            return None;
        }
    };
    let lower = name.to_ascii_lowercase();
    let found = SQL_DIALECTS
        .iter()
        .find(|(canonical, aliases)| *canonical == lower || aliases.contains(&lower.as_str()))
        .map(|(canonical, _)| (*canonical).to_owned());
    if found.is_none() {
        let names = SQL_DIALECTS.map(|(name, _)| name);
        errors.push(
            ConfigError::at(
                &item,
                format!("unknown SQL dialect `{name}`, expected one of {}", names.join(", ")),
            )
            .suggest(closest(name, names)),
        );
    }
    found
}

fn gate(table: &Item<'_>, errors: &mut Vec<ConfigError>) -> Gate {
    let mut gate = Gate { at: Some(table.position()), ..Gate::default() };
    let entries = match table.entries() {
        Ok(entries) => entries,
        Err(e) => {
            errors.push(e.into());
            return gate;
        }
    };
    for (key, item) in entries {
        if key == "new" || key == "overall" {
            let conditions = crate::quality::conditions(&item, key, errors);
            if key == "new" {
                gate.new = conditions;
            } else {
                gate.overall = conditions;
            }
            continue;
        }
        let slot = match key {
            "errors" => &mut gate.errors,
            "warnings" => &mut gate.warnings,
            "notes" => &mut gate.notes,
            "findings" => &mut gate.findings,
            _ => {
                let suggestion = closest(key, GATE_KEYS);
                errors.push(ConfigError::at(&item, format!("unknown key `{key}`")).suggest(suggestion));
                continue;
            }
        };
        match item.as_integer() {
            Ok(n) if n >= 0 => *slot = Some(n.cast_unsigned()),
            Ok(_) => errors.push(ConfigError::at(&item, format!("`{key}` in [gate] cannot be negative"))),
            Err(e) => errors.push(e.into()),
        }
    }
    gate
}

pub(crate) fn strings(item: &Item<'_>) -> Result<Vec<(String, Position)>, ConfigError> {
    item.items()?.map(|element| Ok((element.as_str()?.to_owned(), element.position()))).collect()
}

fn rule_settings(table: &Item<'_>, errors: &mut Vec<ConfigError>) -> Vec<RuleSetting> {
    let entries = match table.entries() {
        Ok(entries) => entries,
        Err(e) => {
            errors.push(e.into());
            return Vec::new();
        }
    };
    let mut out = Vec::new();
    for (pattern, item) in entries {
        if !valid_pattern(pattern) {
            let message = format!(
                "`{pattern}` is not a rule id such as `namespace/package:rule` or `namespace/package:*`"
            );
            errors.push(ConfigError::at(&item, message));
            continue;
        }
        match setting(&item) {
            Ok(setting) => {
                out.push(RuleSetting { pattern: pattern.to_owned(), setting, at: item.position() });
            }
            Err(e) => errors.push(e),
        }
    }
    out
}

pub(crate) fn level(item: &Item<'_>) -> Result<Level, ConfigError> {
    let name = item.as_str()?;
    Level::parse(name).ok_or_else(|| {
        ConfigError::at(item, format!("unknown level `{name}`, expected one of {}", Level::NAMES.join(", ")))
            .suggest(closest(name, Level::NAMES))
    })
}

fn setting(item: &Item<'_>) -> Result<Setting, ConfigError> {
    if item.value().as_str().is_some() {
        return Ok(Setting { level: Some(level(item)?), params: BTreeMap::new() });
    }
    let mut setting = Setting::default();
    for (key, value) in item.entries()? {
        if key == "level" {
            setting.level = Some(level(&value)?);
            continue;
        }
        let param = match value.value() {
            Value::Integer(n) => ParamValue::Integer(*n),
            Value::Boolean(b) => ParamValue::Bool(*b),
            Value::String(s) => ParamValue::String(s.clone()),
            Value::Array(_) => ParamValue::List(strings(&value)?.into_iter().map(|(s, _)| s).collect()),
            other => {
                let message = format!("parameter `{key}` cannot be {}", other.type_name());
                return Err(ConfigError::at(&value, message));
            }
        };
        setting.params.insert(key.to_owned(), param);
    }
    Ok(setting)
}

fn valid_pattern(rule: &str) -> bool {
    let Some((package, name)) = rule.split_once(':') else { return false };
    let part =
        |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    package.split_once('/').is_some_and(|(ns, pkg)| part(ns) && part(pkg)) && (name == "*" || part(name))
}
