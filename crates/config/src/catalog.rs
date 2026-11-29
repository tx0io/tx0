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

impl Param {
    #[must_use]
    pub fn new(name: &str, default: ParamValue, description: &str) -> Self {
        Self { name: name.to_owned(), default, description: description.to_owned() }
    }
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

/// The quality a finding is about, as reports group findings: security, reliability (bugs),
/// maintainability (code smells and style) and performance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Area {
    Security,
    Reliability,
    Maintainability,
    Performance,
}

impl Area {
    pub const ALL: [Self; 4] = [Self::Security, Self::Reliability, Self::Maintainability, Self::Performance];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Security => "security",
            Self::Reliability => "reliability",
            Self::Maintainability => "maintainability",
            Self::Performance => "performance",
        }
    }

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Security => "Security",
            Self::Reliability => "Reliability",
            Self::Maintainability => "Maintainability",
            Self::Performance => "Performance",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.as_str() == text)
    }

    /// The area of a rule with these tags. Security comes first, then performance where a
    /// rule is tagged so, then bugs, concurrency and resources as reliability; everything
    /// else, such as smells, style and deprecations, is maintainability.
    #[must_use]
    pub fn of_tags(tags: &[String]) -> Self {
        let has = |name: &str| tags.iter().any(|t| t == name);
        if has("security") {
            Self::Security
        } else if has("performance") {
            Self::Performance
        } else if has("bug") || has("concurrency") || has("resources") {
            Self::Reliability
        } else {
            Self::Maintainability
        }
    }
}

impl RuleInfo {
    /// The metadata of the rule `name` of a language pack, with the id
    /// `tx0/<language>:<name>`, no parameters and version 1.
    #[must_use]
    pub fn new(language: &str, name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> Self {
        Self {
            id: format!("tx0/{language}:{name}"),
            tier,
            level,
            tags: tags.iter().map(|t| (*t).to_owned()).collect(),
            params: Vec::new(),
            summary: summary.to_owned(),
            version: 1,
        }
    }

    /// The same rule with these parameters, each given as name, default and description.
    #[must_use]
    pub fn with_params<'p>(self, params: impl IntoIterator<Item = (&'p str, ParamValue, &'p str)>) -> Self {
        let params =
            params.into_iter().map(|(name, default, description)| Param::new(name, default, description));
        Self { params: params.collect(), ..self }
    }

    /// The quality area of the rule's findings, from its tags.
    #[must_use]
    pub fn area(&self) -> Area {
        Area::of_tags(&self.tags)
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

#[cfg(test)]
mod tests {
    use super::Area;

    #[test]
    fn areas_from_tags() {
        let tags = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(Area::of_tags(&tags(&["bug", "security", "cwe-89"])), Area::Security);
        assert_eq!(Area::of_tags(&tags(&["bug", "performance"])), Area::Performance);
        assert_eq!(Area::of_tags(&tags(&["concurrency"])), Area::Reliability);
        assert_eq!(Area::of_tags(&tags(&["style"])), Area::Maintainability);
        assert_eq!(Area::of_tags(&[]), Area::Maintainability);
        assert_eq!(Area::parse("security"), Some(Area::Security));
    }
}
