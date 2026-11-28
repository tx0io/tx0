use std::collections::BTreeMap;
use std::fmt;

use crate::Level;

/// How much a project asks for. Each tier includes the ones before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// Bugs and security problems with measured high precision.
    Default,
    /// Adds rules most projects want once they have the default set.
    Recommended,
    /// Adds rules that are right for some projects and noisy for others.
    Strict,
    /// Every rule.
    All,
}

impl Tier {
    pub const ALL: [Self; 4] = [Self::Default, Self::Recommended, Self::Strict, Self::All];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Recommended => "recommended",
            Self::Strict => "strict",
            Self::All => "all",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == text)
    }
}

impl fmt::Display for Tier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What the findings of a rule put at risk. It is derived from the tags of a rule, in one
/// place, so that every language pack sorts the same kind of rule into the same area.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Area {
    /// Code that can be attacked: injection, weak cryptography, leaked secrets.
    Security,
    /// Code that does the wrong thing at run time: crashes, wrong results, leaks, races.
    Reliability,
    /// Code that does the right thing more slowly or with more memory than it needs to.
    Performance,
    /// Code that is correct but harder to read, change or review than it needs to be.
    Maintainability,
}

impl Area {
    pub const ALL: [Self; 4] = [Self::Security, Self::Reliability, Self::Performance, Self::Maintainability];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Security => "security",
            Self::Reliability => "reliability",
            Self::Performance => "performance",
            Self::Maintainability => "maintainability",
        }
    }

    /// The area of a rule with these tags: `security` wins over everything, then the tags
    /// of wrong behaviour (`bug`, `concurrency`, `resources`), then `performance`.
    /// Everything else, such as `style`, `smell` and `maintainability`, is maintainability.
    #[must_use]
    pub fn of<S: AsRef<str>>(tags: &[S]) -> Self {
        let has = |name: &str| tags.iter().any(|t| t.as_ref() == name);
        if has("security") {
            Self::Security
        } else if has("bug") || has("concurrency") || has("resources") {
            Self::Reliability
        } else if has("performance") {
            Self::Performance
        } else {
            Self::Maintainability
        }
    }
}

impl fmt::Display for Area {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The value of a rule parameter.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ParamValue {
    Integer(i64),
    Bool(bool),
    String(String),
    List(Vec<String>),
}

impl ParamValue {
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Integer(_) => "integer",
            Self::Bool(_) => "boolean",
            Self::String(_) => "string",
            Self::List(_) => "list of strings",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub default: ParamValue,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleInfo {
    /// `namespace/package:rule`.
    pub id: String,
    pub tier: Tier,
    pub level: Level,
    /// Classifications such as `security`, `cwe-89` or `owasp-a03`.
    pub tags: Vec<String>,
    pub params: Vec<Param>,
    pub summary: String,
    /// Raised whenever the rule's behaviour changes, so cached results are not reused.
    pub version: u32,
}

impl RuleInfo {
    /// The area of the rule, derived from its tags.
    #[must_use]
    pub fn area(&self) -> Area {
        Area::of(&self.tags)
    }
}

/// A named selection of rules, such as all rules tagged for a compliance standard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset {
    pub name: String,
    /// A rule is selected if it has a tag that starts with one of these.
    pub tag_prefixes: Vec<String>,
    pub description: String,
}

impl Preset {
    #[must_use]
    pub fn selects(&self, rule: &RuleInfo) -> bool {
        rule.tags.iter().any(|tag| self.tag_prefixes.iter().any(|prefix| tag.starts_with(prefix.as_str())))
    }
}

/// The installed rules and presets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    rules: BTreeMap<String, RuleInfo>,
    presets: BTreeMap<String, Preset>,
}

impl Catalog {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a rule, replacing one with the same id.
    pub fn add_rule(&mut self, rule: RuleInfo) {
        self.rules.insert(rule.id.clone(), rule);
    }

    pub fn add_preset(&mut self, preset: Preset) {
        self.presets.insert(preset.name.clone(), preset);
    }

    #[must_use]
    pub fn rule(&self, id: &str) -> Option<&RuleInfo> {
        self.rules.get(id)
    }

    /// Rules sorted by id.
    pub fn rules(&self) -> impl Iterator<Item = &RuleInfo> {
        self.rules.values()
    }

    #[must_use]
    pub fn preset(&self, name: &str) -> Option<&Preset> {
        self.presets.get(name)
    }

    pub fn presets(&self) -> impl Iterator<Item = &Preset> {
        self.presets.values()
    }
}
