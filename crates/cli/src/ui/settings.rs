//! The settings view: every setting of `tx0.toml` with its value, where the value comes
//! from and a line about what it does, and the rule catalogue. A change is made on the text
//! of `tx0.toml` with [`tx0_config::edit`], which keeps comments and formatting, checked
//! with the same reader `tx0 check` uses, and shown as a diff before it is written.

use std::path::Path;

use tx0_config::edit::{self, PackField, Place, RuleScope};
use tx0_config::packs::{self, Depth, Selection};
use tx0_config::{Catalog, Config, Level, ParamValue, Reason, RuleInfo, Tier};
use tx0_toml::Value;

use super::model::short_rule;
use super::views::ListState;
use crate::check::{BASELINE_FILE, CONFIG_FILE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Section {
    General,
    Packs,
    Rules,
    Overrides,
    Duplicates,
    Gate,
    Coverage,
}

impl Section {
    pub(crate) const ALL: [Self; 7] = [
        Self::General,
        Self::Packs,
        Self::Rules,
        Self::Overrides,
        Self::Duplicates,
        Self::Gate,
        Self::Coverage,
    ];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Packs => "Packs",
            Self::Rules => "Rules",
            Self::Overrides => "Overrides",
            Self::Duplicates => "Duplicates",
            Self::Gate => "Gate",
            Self::Coverage => "Coverage",
        }
    }

    pub(crate) fn about(self) -> &'static str {
        match self {
            Self::General => "Which rules run and which files are checked.",
            Self::Packs => "A tier and the deepest rules for each topic, over the tier of General.",
            Self::Rules => "Every installed rule: turn it on or off, set its level and parameters.",
            Self::Overrides => "Settings for some paths only, such as tests or generated code.",
            Self::Duplicates => "How duplicated code is found and reported.",
            Self::Gate => "When a check passes: limits on findings, on new code and on the whole tree.",
            Self::Coverage => "Coverage reports to read for the gate and the metrics.",
        }
    }
}

/// How a setting's value is edited.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Edit {
    /// Shown only.
    None,
    /// One of a few values, chosen from a menu.
    Choice {
        place: Place,
        key: String,
        options: Vec<String>,
        default: String,
    },
    Integer {
        place: Place,
        key: String,
    },
    /// A percentage, written as a number from 0 to 100.
    Percent {
        place: Place,
        key: String,
    },
    Text {
        place: Place,
        key: String,
    },
    /// A list of strings, typed separated by commas.
    List {
        place: Place,
        key: String,
    },
    /// The level of a rule, for the project or some paths.
    Level {
        rule: String,
        scope: RuleScope,
    },
    /// A parameter of a rule, of the kind of its default.
    Param {
        rule: String,
        name: String,
        default: ParamValue,
    },
    /// Opens the card of a rule.
    Rule(String),
    /// The entry of packs in `[packs]`: Enter chooses its tier or depth, left and right step
    /// its tier.
    Pack {
        pattern: String,
    },
    /// The tier or the depth of an entry of `[packs]`, as a menu chooses it; `inherit`
    /// removes it.
    PackField {
        pattern: String,
        field: PackField,
    },
}

/// The value that removes the tier or depth of a pack entry, so other entries decide.
pub(crate) const INHERIT: &str = "inherit";

/// A row of the settings: a setting, a rule, or a heading.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub(crate) label: String,
    pub(crate) value: String,
    pub(crate) source: String,
    pub(crate) help: String,
    pub(crate) edit: Edit,
    /// A heading: shown in bold, skipped by the cursor where it can be.
    pub(crate) heading: bool,
    /// For rules: whether it runs, and its level, for the colors.
    pub(crate) on: Option<bool>,
}

impl Row {
    fn new(label: &str, value: String, source: String, help: impl Into<String>, edit: Edit) -> Self {
        Self { label: label.into(), value, source, help: help.into(), edit, heading: false, on: None }
    }

    fn heading(label: &str, help: &str) -> Self {
        Self {
            label: label.into(),
            value: String::new(),
            source: String::new(),
            help: help.into(),
            edit: Edit::None,
            heading: true,
            on: None,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Settings {
    pub(crate) section: usize,
    /// Whether the list of sections has the focus, rather than the settings.
    pub(crate) in_sections: bool,
    pub(crate) list: ListState,
    /// The filter of the rule catalogue.
    pub(crate) query: String,
    /// The rule whose card is open.
    pub(crate) rule: Option<String>,
    /// The text of `tx0.toml` as read, empty when there is none.
    pub(crate) text: String,
    pub(crate) exists: bool,
    pub(crate) config: Config,
    /// Why `tx0.toml` cannot be used, while it cannot.
    pub(crate) error: Option<String>,
    /// The tier given with `--tier`, which wins over `tx0.toml`.
    pub(crate) flag_tier: Option<Tier>,
    pub(crate) rows: Vec<Row>,
}

impl Settings {
    pub(crate) fn open(root: &Path, catalog: &Catalog, flag_tier: Option<Tier>) -> Self {
        let mut settings = Self {
            section: 0,
            in_sections: true,
            list: ListState::default(),
            query: String::new(),
            rule: None,
            text: String::new(),
            exists: false,
            config: Config::default(),
            error: None,
            flag_tier,
            rows: Vec::new(),
        };
        settings.reload(root, catalog);
        settings
    }

    pub(crate) fn section(&self) -> Section {
        Section::ALL[self.section.min(Section::ALL.len() - 1)]
    }

    /// Reads `tx0.toml` again and rebuilds the rows.
    pub(crate) fn reload(&mut self, root: &Path, catalog: &Catalog) {
        if let Ok(text) = std::fs::read_to_string(root.join(CONFIG_FILE)) {
            self.text = text;
            self.exists = true;
        } else {
            self.text.clear();
            self.exists = false;
        }
        match validate(&self.text, catalog) {
            Ok(config) => {
                self.config = config;
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
        self.rebuild(catalog);
    }

    pub(crate) fn rebuild(&mut self, catalog: &Catalog) {
        self.rows = match self.section() {
            Section::General => self.general(catalog),
            Section::Packs => self.packs(catalog),
            Section::Rules => match self.rule.clone() {
                Some(rule) => self.rule_card(catalog, &rule),
                None => self.catalogue(catalog),
            },
            Section::Overrides => self.overrides(),
            Section::Duplicates => self.duplicates(),
            Section::Gate => self.gate(),
            Section::Coverage => self.coverage(),
        };
        let len = self.rows.len();
        self.list.select(self.list.selected, len);
    }

    fn at(line: Option<tx0_toml::Position>) -> String {
        line.map_or_else(|| "default".to_owned(), |p| format!("tx0.toml:{}", p.line))
    }

    fn general(&self, catalog: &Catalog) -> Vec<Row> {
        let config = &self.config;
        let tier_source =
            if self.flag_tier.is_some() { "--tier".to_owned() } else { Self::at(config.tier_at) };
        let tier = self.flag_tier.unwrap_or(config.tier);
        let presets: Vec<String> = catalog.presets().map(|p| p.name.clone()).collect();
        let chosen: Vec<&str> = config.presets.iter().map(|(n, _)| n.as_str()).collect();
        let set = |present: bool| if present { "tx0.toml".to_owned() } else { "default".to_owned() };
        vec![
            Row::new(
                "tier",
                tier.as_str().to_owned(),
                tier_source,
                "Which rules run: default finds bugs and security problems; recommended, strict \
                 and all add more, each including the ones before.",
                Edit::Choice {
                    place: Place::top(),
                    key: "tier".into(),
                    options: Tier::ALL.iter().map(|t| t.as_str().to_owned()).collect(),
                    default: "default".into(),
                },
            ),
            Row::new(
                "presets",
                if chosen.is_empty() { "none".into() } else { chosen.join(", ") },
                set(!chosen.is_empty()),
                format!(
                    "Named selections of rules that turn on the rules with their tags. Installed: {}.",
                    if presets.is_empty() { "none".into() } else { presets.join(", ") }
                ),
                Edit::List { place: Place::top(), key: "presets".into() },
            ),
            Row::new(
                "exclude",
                list_text(&config.exclude, "nothing"),
                set(!config.exclude.is_empty()),
                "Paths that are not checked at all, as globs written like in .gitignore.",
                Edit::List { place: Place::top(), key: "exclude".into() },
            ),
            Row::new(
                "baseline",
                config.baseline.clone().unwrap_or_else(|| BASELINE_FILE.to_owned()),
                set(config.baseline.is_some()),
                "The file of accepted findings that `tx0 baseline` writes; findings in it are not new.",
                Edit::Text { place: Place::top(), key: "baseline".into() },
            ),
        ]
    }

    /// The profile, the deepest rules, and each theme and pack with the tier and depth it
    /// gets and where they are set.
    fn packs(&self, catalog: &Catalog) -> Vec<Row> {
        let mut config = self.config.clone();
        if let Some(tier) = self.flag_tier {
            config.tier = tier;
            config.tier_at = None;
            config.tier_profile = None;
        }
        let profile = config.profile.map_or("none", |(name, _)| name);
        let mut options = vec!["none".to_owned()];
        options.extend(packs::PROFILES.iter().map(|p| p.name.to_owned()));
        let cap =
            config.depth.iter().filter(|d| d.origin == tx0_config::Origin::File).find_map(|d| match d.rule {
                tx0_config::DepthRule::Cap(depth) => Some((depth, d.at)),
                tx0_config::DepthRule::Level(..) => None,
            });
        let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for (_, pack) in catalog.rules_with_packs() {
            *counts.entry(pack.id).or_default() += 1;
        }
        let mut rows = vec![
            Row::new(
                "profile",
                profile.to_owned(),
                Self::at(config.profile.and_then(|(_, at)| at)),
                "A named choice of packs, depth and tier for every command: agent, ci or audit, \
                 each running at least what the one before runs. tx0.toml wins over it.",
                Edit::Choice { place: Place::top(), key: "profile".into(), options, default: "none".into() },
            ),
            Row::new(
                "depth",
                cap.map_or("deep", |(d, _)| d.as_str()).to_owned(),
                Self::at(cap.and_then(|(_, at)| at)),
                "The deepest rules that run where no pack says: fast looks at one file, project at \
                 declarations across files, deep follows values across functions and files.",
                Edit::Choice {
                    place: Place::table("depth"),
                    key: "default".into(),
                    options: Depth::ALL.iter().map(|d| d.as_str().to_owned()).collect(),
                    default: "deep".into(),
                },
            ),
        ];
        for theme in packs::THEMES {
            rows.push(Row::heading(theme.name, theme.description));
            let all = format!("{}/*", theme.name);
            let mut row = Self::pack_row(&config, &format!("{} (all)", theme.name), &all, None);
            row.help = format!("Every pack of {}: {}", theme.name, theme.description);
            rows.push(row);
            for pack in packs::PACKS.iter().filter(|p| p.theme() == theme.name) {
                let name = pack.id.split_once('/').map_or(pack.id, |(_, n)| n);
                let count = counts.get(pack.id).copied().unwrap_or(0);
                rows.push(Self::pack_row(&config, &format!("  {name}"), pack.id, Some((pack, count))));
            }
        }
        rows
    }

    /// A row for the entry of `pattern`: the tier and depth the configuration gives it.
    fn pack_row(
        config: &Config,
        label: &str,
        pattern: &str,
        pack: Option<(&tx0_config::Pack, usize)>,
    ) -> Row {
        // A theme shows what its first pack gets from entries for the theme or above.
        let probe = pack.map_or_else(
            || {
                let theme = pattern.trim_end_matches("/*");
                packs::PACKS.iter().find(|p| p.theme() == theme).copied().unwrap_or(packs::PACKS[0])
            },
            |(p, _)| *p,
        );
        let mut scoped = config.clone();
        if pack.is_none() {
            scoped.packs.retain(|s| packs::specificity(&s.pattern) <= 1);
        }
        let state = crate::check::pack_state(&scoped, &probe);
        let own = config.packs.iter().rev().find(|s| s.pattern == pattern);
        let source =
            own.map_or_else(|| state.tier_from.clone(), |s| crate::check::origin_text(&s.origin, s.at));
        let help = match pack {
            Some((p, count)) => format!(
                "{} ({count} rules). Tier from {}; depth from {}. Enter chooses, left and right step the tier.",
                p.description, state.tier_from, state.depth_from
            ),
            None => String::new(),
        };
        let mut row = Row::new(
            label,
            format!("{} {} {}", state.tier, self_dot(), state.depth.map_or("deep", Depth::as_str)),
            source,
            help,
            Edit::Pack { pattern: pattern.to_owned() },
        );
        row.on = Some(state.tier != "off");
        row
    }

    /// The rules that match the filter, with their state for the whole project.
    fn catalogue(&self, catalog: &Catalog) -> Vec<Row> {
        let query = self.query.trim().to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        let mut rows = Vec::new();
        for rule in catalog.rules() {
            let area = rule.area().as_str();
            let hay = format!("{} {} {} {}", rule.id, rule.summary, rule.tags.join(" "), area).to_lowercase();
            if !words.iter().all(|w| hay.contains(w)) {
                continue;
            }
            let (level, source) = self.effective(catalog, rule);
            let mut row = Row::new(
                short_rule(&rule.id),
                level.as_str().to_owned(),
                source,
                rule.summary.clone(),
                Edit::Rule(rule.id.clone()),
            );
            row.on = Some(level != Level::Off);
            rows.push(row);
        }
        rows
    }

    /// The level of a rule for the project, and what decided it.
    pub(crate) fn effective(&self, catalog: &Catalog, rule: &RuleInfo) -> (Level, String) {
        let mut config = self.config.clone();
        if let Some(tier) = self.flag_tier {
            config.tier = tier;
        }
        let Some(effective) = tx0_config::resolve_rule(catalog, &config, "", &rule.id) else {
            return (Level::Off, String::new());
        };
        let source = match effective.because.last() {
            Some(Reason::Rule { at, .. } | Reason::Override { at, .. }) => format!("tx0.toml:{}", at.line),
            Some(Reason::Preset { name, .. }) => format!("preset {name}"),
            Some(Reason::Excluded { .. }) => "excluded".into(),
            Some(Reason::Tier { rule_tier, .. }) => format!("tier {}", rule_tier.as_str()),
            Some(Reason::ProfileTier { profile, .. }) => format!("profile {profile}"),
            Some(
                Reason::Pack { at, origin, .. }
                | Reason::DepthLevel { at, origin, .. }
                | Reason::DepthCap { at, origin, .. },
            ) => crate::check::origin_text(origin, *at),
            None => String::new(),
        };
        (effective.level, source)
    }

    fn rule_card(&self, catalog: &Catalog, id: &str) -> Vec<Row> {
        let Some(rule) = catalog.rule(id) else { return Vec::new() };
        let (level, source) = self.effective(catalog, rule);
        let mut level_row = Row::new(
            "level",
            level.as_str().to_owned(),
            source,
            format!(
                "off, note, warning or error for the whole project. Its own level is {}; it is in \
                 tier {}.",
                rule.level.as_str(),
                rule.tier.as_str()
            ),
            Edit::Level { rule: rule.id.clone(), scope: RuleScope::Project },
        );
        level_row.on = Some(level != Level::Off);
        let mut rows = vec![level_row];
        let mut config = self.config.clone();
        if let Some(tier) = self.flag_tier {
            config.tier = tier;
        }
        let effective = tx0_config::resolve_rule(catalog, &config, "", id);
        for param in &rule.params {
            let value = effective.as_ref().and_then(|e| e.params.get(&param.name)).unwrap_or(&param.default);
            let set = self
                .config
                .rules
                .iter()
                .rev()
                .find(|s| s.matches(id) && s.setting.params.contains_key(&param.name))
                .map_or_else(|| "default".to_owned(), |s| format!("tx0.toml:{}", s.at.line));
            rows.push(Row::new(
                &param.name,
                param_text(value),
                set,
                format!(
                    "{} ({}; default {})",
                    param.description,
                    param.default.kind(),
                    param_text(&param.default)
                ),
                Edit::Param { rule: id.to_owned(), name: param.name.clone(), default: param.default.clone() },
            ));
        }
        rows
    }

    fn overrides(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        for entry in &self.config.overrides {
            rows.push(Row::heading(
                &entry.paths.join(", "),
                &format!("Applies to files matching these globs (tx0.toml:{}).", entry.at.line),
            ));
            for setting in &entry.rules {
                let level =
                    setting.setting.level.map_or_else(|| "parameters".to_owned(), |l| l.as_str().into());
                let mut row = Row::new(
                    &format!("  {}", short_rule(&setting.pattern)),
                    level,
                    format!("tx0.toml:{}", setting.at.line),
                    "The level of the rule in these files. Change it, or set it to the default to remove it.",
                    Edit::Level {
                        rule: setting.pattern.clone(),
                        scope: RuleScope::Paths(entry.paths.clone()),
                    },
                );
                row.on = setting.setting.level.map(|l| l != Level::Off);
                rows.push(row);
            }
        }
        if rows.is_empty() {
            rows.push(Row::heading(
                "No overrides yet.",
                "Add one from a finding: press a on it and turn its rule off for the file or directory.",
            ));
        }
        rows
    }

    fn duplicates(&self) -> Vec<Row> {
        let d = &self.config.duplicates;
        let place = Place::table("duplicates");
        let source = |present: bool| if present { "tx0.toml".to_owned() } else { "default".to_owned() };
        let reported = d.reported();
        vec![
            Row::heading(
                if reported { "Duplicated code is reported." } else { "Duplicated code is not reported." },
                "Only with a [duplicates] table are duplicates reported as findings; changing a value here adds it.",
            ),
            Row::new(
                "min_tokens",
                d.min_tokens.to_string(),
                source(d.at.is_some()),
                "The fewest tokens a duplicated run has; at least 10.",
                Edit::Integer { place: place.clone(), key: "min_tokens".into() },
            ),
            Row::new(
                "min_lines",
                d.min_lines.to_string(),
                source(d.at.is_some()),
                "The fewest lines a duplicated run spans; at least 1.",
                Edit::Integer { place: place.clone(), key: "min_lines".into() },
            ),
            Row::new(
                "exclude",
                list_text(&d.exclude, "nothing"),
                source(!d.exclude.is_empty()),
                "Paths not searched for duplicates, as globs like exclude.",
                Edit::List { place: place.clone(), key: "exclude".into() },
            ),
            Row::new(
                "level",
                d.level.as_str().to_owned(),
                source(d.at.is_some()),
                "The level of duplicate-code findings; off searches but reports nothing.",
                Edit::Choice { place, key: "level".into(), options: levels(), default: "warning".into() },
            ),
        ]
    }

    fn gate(&self) -> Vec<Row> {
        let gate = &self.config.gate;
        let mut rows = vec![Row::heading(
            "Findings a check may report",
            "Without a [gate] table, any finding fails `tx0 check`. Empty means no limit.",
        )];
        let count = |n: Option<u64>| n.map_or_else(|| "no limit".to_owned(), |n| n.to_string());
        let source = |n: bool| if n { "tx0.toml".to_owned() } else { "default".to_owned() };
        for (key, value, help) in [
            ("errors", gate.errors, "The most errors a check may report and still pass."),
            ("warnings", gate.warnings, "The most warnings a check may report and still pass."),
            ("notes", gate.notes, "The most notes a check may report and still pass."),
            ("findings", gate.findings, "The most findings of any level a check may report."),
        ] {
            rows.push(Row::new(
                key,
                count(value),
                source(value.is_some()),
                help,
                Edit::Integer { place: Place::table("gate"), key: key.into() },
            ));
        }
        for (name, conditions, about) in
            [("new", &gate.new, "on new code"), ("overall", &gate.overall, "on the whole tree")]
        {
            rows.push(Row::heading(
                &format!("tx0 gate {about}"),
                &format!("Conditions `tx0 gate` checks {about}, from [gate.{name}]. Empty means none."),
            ));
            let place = Place::table(&format!("gate.{name}"));
            let percent = |n: Option<u32>| {
                n.map_or_else(|| "none".to_owned(), |n| format!("{}%", f64::from(n) / 100.0))
            };
            for (key, value, edit, help) in [
                ("errors", count(conditions.errors), 'i', "The most errors."),
                ("warnings", count(conditions.warnings), 'i', "The most warnings."),
                ("notes", count(conditions.notes), 'i', "The most notes."),
                ("findings", count(conditions.findings), 'i', "The most findings of any level."),
                (
                    "duplication",
                    percent(conditions.duplication),
                    'p',
                    "The largest share of duplicated lines.",
                ),
                (
                    "complexity",
                    conditions.complexity.map_or_else(|| "none".to_owned(), |n| n.to_string()),
                    'i',
                    "The highest complexity of a function.",
                ),
                ("coverage", percent(conditions.coverage), 'p', "The smallest share of covered lines."),
            ] {
                let present = !matches!(value.as_str(), "none" | "no limit");
                let edit = if edit == 'p' {
                    Edit::Percent { place: place.clone(), key: key.into() }
                } else {
                    Edit::Integer { place: place.clone(), key: key.into() }
                };
                let value = if value == "no limit" { "none".into() } else { value };
                rows.push(Row::new(key, value, source(present), help, edit));
            }
        }
        rows
    }

    fn coverage(&self) -> Vec<Row> {
        let reports = &self.config.coverage.reports;
        vec![Row::new(
            "reports",
            list_text(reports, "none"),
            if reports.is_empty() { "default".into() } else { "tx0.toml".into() },
            "Paths of lcov, Cobertura or JaCoCo reports, relative to the root.",
            Edit::List { place: Place::table("coverage"), key: "reports".into() },
        )]
    }
}

fn levels() -> Vec<String> {
    [Level::Off, Level::Note, Level::Warning, Level::Error].iter().map(|l| l.as_str().to_owned()).collect()
}

fn list_text(items: &[String], empty: &str) -> String {
    if items.is_empty() { empty.to_owned() } else { items.join(", ") }
}

pub(crate) fn param_text(value: &ParamValue) -> String {
    match value {
        ParamValue::Integer(n) => n.to_string(),
        ParamValue::Bool(b) => b.to_string(),
        ParamValue::String(s) => s.clone(),
        ParamValue::List(items) => items.join(", "),
    }
}

/// Reads `text` as `tx0 check` would: the TOML, the keys and values, and the rules,
/// presets and parameters it names.
pub(crate) fn validate(text: &str, catalog: &Catalog) -> Result<Config, String> {
    let config = Config::parse(text)
        .map_err(|errors| errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))?;
    let problems = config.check(catalog);
    if problems.is_empty() {
        Ok(config)
    } else {
        Err(problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))
    }
}

/// The value typed for an edit, as TOML; `None` for an empty answer, which removes the
/// setting so its default applies.
pub(crate) fn parse_typed(edit: &Edit, typed: &str) -> Result<Option<Value>, String> {
    let typed = typed.trim();
    if typed.is_empty() || typed == "none" || typed == "no limit" || typed == "default" {
        return Ok(None);
    }
    let list =
        || Value::Array(typed.split(',').map(str::trim).filter(|s| !s.is_empty()).map(Value::from).collect());
    match edit {
        Edit::Integer { .. } => typed
            .parse::<i64>()
            .map(|n| Some(Value::Integer(n)))
            .map_err(|_| format!("`{typed}` is not a whole number")),
        Edit::Percent { .. } => {
            let number = typed.trim_end_matches('%').trim();
            if let Ok(n) = number.parse::<i64>() {
                Ok(Some(Value::Integer(n)))
            } else {
                number
                    .parse::<f64>()
                    .map(|f| Some(Value::Float(f)))
                    .map_err(|_| format!("`{typed}` is not a percentage"))
            }
        }
        Edit::Text { .. } => Ok(Some(Value::from(typed))),
        Edit::List { .. } => Ok(Some(list())),
        Edit::Param { default, .. } => match default {
            ParamValue::Integer(_) => typed
                .parse::<i64>()
                .map(|n| Some(Value::Integer(n)))
                .map_err(|_| format!("`{typed}` is not a whole number")),
            ParamValue::Bool(_) => match typed {
                "true" | "yes" | "on" => Ok(Some(Value::Boolean(true))),
                "false" | "no" | "off" => Ok(Some(Value::Boolean(false))),
                _ => Err(format!("`{typed}` is not true or false")),
            },
            ParamValue::String(_) => Ok(Some(Value::from(typed))),
            ParamValue::List(_) => Ok(Some(list())),
        },
        _ => Err("this setting is not typed".into()),
    }
}

/// A parameter value from TOML.
fn param_from(value: &Value) -> Option<ParamValue> {
    Some(match value {
        Value::Integer(n) => ParamValue::Integer(*n),
        Value::Boolean(b) => ParamValue::Bool(*b),
        Value::String(s) => ParamValue::String(s.clone()),
        Value::Array(items) => {
            ParamValue::List(items.iter().map(|v| v.as_str().map(str::to_owned)).collect::<Option<Vec<_>>>()?)
        }
        _ => return None,
    })
}

/// The text of `tx0.toml` after setting what `edit` names to `value`.
pub(crate) fn apply(text: &str, edit: &Edit, value: Option<&Value>) -> Result<String, String> {
    let result = match edit {
        Edit::Choice { place, key, .. }
        | Edit::Integer { place, key }
        | Edit::Percent { place, key }
        | Edit::Text { place, key }
        | Edit::List { place, key } => edit::set(text, place, key, value),
        Edit::Level { rule, scope } => {
            let level = match value.and_then(Value::as_str) {
                None => None,
                Some(name) => Some(level_named(name).ok_or_else(|| format!("unknown level `{name}`"))?),
            };
            edit::set_rule_level(text, scope, rule, level)
        }
        Edit::Param { rule, name, .. } => {
            let param = match value {
                None => None,
                Some(v) => Some(param_from(v).ok_or("not a value a parameter can have")?),
            };
            edit::set_rule_param(text, rule, name, param.as_ref())
        }
        Edit::PackField { pattern, field } => {
            let value = value.and_then(Value::as_str).filter(|v| *v != INHERIT);
            let valid = match field {
                PackField::Tier => value.is_none_or(|v| Selection::parse(v).is_some()),
                PackField::Depth => value.is_none_or(|v| Depth::parse(v).is_some()),
            };
            if !valid {
                return Err(format!("`{}` is not a {}", value.unwrap_or_default(), field.key()));
            }
            edit::set_pack(text, pattern, *field, value)
        }
        Edit::Pack { pattern } => {
            let value = value.and_then(Value::as_str).filter(|v| *v != INHERIT);
            edit::set_pack(text, pattern, PackField::Tier, value)
        }
        Edit::None | Edit::Rule(_) => return Err("this row cannot be changed".into()),
    };
    result.map_err(|e| e.0)
}

/// The separator between the tier and the depth of a pack row.
fn self_dot() -> &'static str {
    "/"
}

/// The tier of a pack row, from its value as shown.
pub(crate) fn pack_tier(value: &str) -> &str {
    value.split(" / ").next().unwrap_or(value)
}

/// The next tier of a pack up or down, between off and all.
pub(crate) fn step_selection(current: &str, up: bool) -> &'static str {
    let names = Selection::NAMES;
    let i = names.iter().position(|n| *n == current).unwrap_or(0);
    if up { names[(i + 1).min(names.len() - 1)] } else { names[i.saturating_sub(1)] }
}

pub(crate) fn level_named(name: &str) -> Option<Level> {
    [Level::Off, Level::Note, Level::Warning, Level::Error].into_iter().find(|l| l.as_str() == name)
}

/// The next level up or down from `level`, between off and error.
pub(crate) fn step_level(level: Level, up: bool) -> Level {
    let order = [Level::Off, Level::Note, Level::Warning, Level::Error];
    let i = order.iter().position(|l| *l == level).unwrap_or(0);
    if up { order[(i + 1).min(3)] } else { order[i.saturating_sub(1)] }
}

#[cfg(test)]
mod tests {
    use super::{Edit, apply, parse_typed, step_level};
    use tx0_config::Level;
    use tx0_config::edit::{Place, RuleScope};
    use tx0_toml::Value;

    #[test]
    fn typed_values_and_levels() {
        let int = Edit::Integer { place: Place::table("gate"), key: "errors".into() };
        assert_eq!(parse_typed(&int, " 3 "), Ok(Some(Value::Integer(3))));
        assert_eq!(parse_typed(&int, ""), Ok(None));
        assert!(parse_typed(&int, "x").is_err());
        let percent = Edit::Percent { place: Place::table("gate.new"), key: "coverage".into() };
        assert_eq!(parse_typed(&percent, "12.5%"), Ok(Some(Value::Float(12.5))));
        let list = Edit::List { place: Place::top(), key: "exclude".into() };
        assert_eq!(
            parse_typed(&list, "a/**, b"),
            Ok(Some(Value::Array(vec![Value::from("a/**"), Value::from("b")])))
        );
        assert_eq!(step_level(Level::Off, true), Level::Note);
        assert_eq!(step_level(Level::Error, true), Level::Error);
        let level = Edit::Level { rule: "tx0/go:x".into(), scope: RuleScope::Project };
        let out = apply("# keep\n", &level, Some(&Value::from("off"))).unwrap();
        assert_eq!(out, "# keep\n\n[rules]\n\"tx0/go:x\" = \"off\"\n");
    }
}
