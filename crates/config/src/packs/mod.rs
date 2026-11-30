//! Packs, depth and profiles: three ways to choose rules besides the tier.
//!
//! Every rule is in exactly one pack, an analysis topic such as `security/injection` or
//! `reliability/null-safety`. Packs are grouped into themes, the part of the id before the
//! slash. A pack means the same in every language: a rule of Go and a rule of Java that
//! look for the same kind of problem are in the same pack.
//!
//! The pack of a rule is worked out from its id and tags (see [`classify`]): weaknesses
//! (`cwe-89`) decide for security rules, words of the rule's name for the others, within
//! the quality area its tags give (see [`crate::Area`]). The words are in [`words`], in
//! the order they are tried, so the mapping can be read and changed in one place; the
//! table in `docs/packs.md` shows the result for every installed rule.
//!
//! Each rule also has a [`Depth`]: whether it looks at one file, at the declarations of
//! the whole project, or along values across functions and files.

mod words;

use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;

use crate::{Preset, RuleInfo, Tier};

/// How far a rule looks, which is what it costs. Each depth includes the ones before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Depth {
    /// One file at a time, including the flow of values within its functions.
    Fast,
    /// The declarations of the whole project: types, imports and members across files.
    Project,
    /// Values followed across functions and files, such as input that reaches a query.
    Deep,
}

impl Depth {
    pub const ALL: [Self; 3] = [Self::Fast, Self::Project, Self::Deep];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fast => "fast",
            Self::Project => "project",
            Self::Deep => "deep",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.as_str() == text)
    }

    /// What the rules of this depth look at, in one sentence.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Fast => "One file at a time, including the flow of values within its functions.",
            Self::Project => {
                "The declarations of the whole project: types, imports and members across files."
            }
            Self::Deep => "Values followed across functions and files, such as input that reaches a query.",
        }
    }
}

impl fmt::Display for Depth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a pack entry asks for: no rules of the pack, or the rules of a tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Selection {
    Off,
    Tier(Tier),
}

impl Selection {
    pub const NAMES: [&'static str; 5] = ["off", "default", "recommended", "strict", "all"];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Tier(tier) => tier.as_str(),
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if text == "off" { Some(Self::Off) } else { Tier::parse(text).map(Self::Tier) }
    }

    /// Whether a rule of `tier` is selected.
    #[must_use]
    pub fn includes(self, tier: Tier) -> bool {
        match self {
            Self::Off => false,
            Self::Tier(chosen) => tier <= chosen,
        }
    }
}

impl fmt::Display for Selection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A theme: packs about one quality of the code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub name: &'static str,
    pub description: &'static str,
}

/// One analysis topic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pack {
    /// `theme/name`.
    pub id: &'static str,
    pub description: &'static str,
}

impl Pack {
    /// The theme, the part of the id before the slash.
    #[must_use]
    pub fn theme(&self) -> &'static str {
        self.id.split_once('/').map_or(self.id, |(theme, _)| theme)
    }
}

impl fmt::Display for Pack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id)
    }
}

pub const THEMES: &[Theme] = &[
    Theme { name: "security", description: "Weaknesses an attacker can use." },
    Theme { name: "reliability", description: "Code that does not do what it appears to do." },
    Theme { name: "performance", description: "Work that costs more time or memory than it needs to." },
    Theme { name: "maintainability", description: "Code that is harder to change than it needs to be." },
    Theme { name: "style", description: "Names, layout, documentation and the idioms of each language." },
    Theme {
        name: "accessibility",
        description: "Pages and components that assistive technology cannot use.",
    },
    Theme { name: "frameworks", description: "The rules of one framework or library, beyond the language." },
];

const fn pack(id: &'static str, description: &'static str) -> Pack {
    Pack { id, description }
}

pub const PACKS: &[Pack] = &[
    pack(
        "security/injection",
        "SQL, commands, LDAP, XPath, templates, code evaluation, XML entities and log lines built from input",
    ),
    pack("security/path-traversal", "file paths from input that leave the directory meant for them"),
    pack("security/ssrf", "servers that send requests to addresses from input"),
    pack("security/xss", "input written into pages without the encoding of its place"),
    pack("security/deserialization", "objects read from untrusted data with formats that run code"),
    pack("security/open-redirect", "redirects to locations from input"),
    pack("security/crypto", "weak algorithms, keys and randomness, and TLS without verification"),
    pack("security/authn-authz", "authentication, sessions, cookies, CSRF, permissions and privileges"),
    pack("security/secrets", "credentials and keys written into code and files"),
    pack("security/sensitive-data", "secrets and personal data in logs, responses and shared storage"),
    pack("security/files", "file permissions, temporary files and checks raced by changes"),
    pack("security/denial-of-service", "requests, archives and allocations without limits"),
    pack(
        "security/configuration",
        "debug modes, CORS, security headers, listening addresses, hidden characters, and the supply chain: \
         dependency versions, repositories and the integrity of included code",
    ),
    pack(
        "security/iac",
        "infrastructure written as code: public buckets, open policies, privileged containers, unencrypted storage",
    ),
    pack("reliability/null-safety", "values that are null or nil where they are used"),
    pack(
        "reliability/resources",
        "files, connections, cancel functions and other resources that are not released",
    ),
    pack(
        "reliability/error-handling",
        "errors and exceptions that are ignored, swallowed, too broad or lost",
    ),
    pack("reliability/concurrency", "races, locks, threads, goroutines, coroutines and async code"),
    pack(
        "reliability/memory-safety",
        "use after free, double free, bounds, uninitialized memory and unsafe code",
    ),
    pack("reliability/arithmetic", "overflow, division, precision, signs, shifts and numeric literals"),
    pack("reliability/control-flow", "unreachable code, endless loops, decided conditions and fall-through"),
    pack("reliability/logic", "expressions and statements that do not do what they appear to do"),
    pack(
        "reliability/api-misuse",
        "calls with wrong arguments, ignored results and deprecated or removed APIs",
    ),
    pack("reliability/equality", "equality, identity, hashing and comparison"),
    pack("reliability/collections", "indexes, iteration, keys and the contents of collections"),
    pack(
        "reliability/strings-and-regex",
        "strings, characters, escapes and regular expressions that do not match",
    ),
    pack("reliability/time-and-locale", "dates, durations, time zones, locales and character sets"),
    pack(
        "reliability/object-contracts",
        "overriding, constructors, cloning, serialization, finalizers and enums",
    ),
    pack("performance/algorithmic", "repeated work and searches that cost more than they need to"),
    pack("performance/allocation", "allocations, copies, boxing and string building"),
    pack("performance/io", "I/O, queries, network clients, blocking calls and device sensors"),
    pack("performance/regex", "regular expressions that backtrack or are compiled again and again"),
    pack("maintainability/complexity", "size and complexity of functions, classes and files"),
    pack("maintainability/duplication", "code, literals and branches written twice"),
    pack("maintainability/dead-code", "unused, empty and commented-out code"),
    pack("maintainability/design", "structure, coupling, visibility, global state and other code smells"),
    pack("maintainability/seo", "titles, descriptions and viewports that search engines and browsers read"),
    pack("maintainability/tests", "tests that check nothing, assertions that cannot fail and test setup"),
    pack("style/naming", "names that do not follow the conventions of the language or hide others"),
    pack("style/conventions", "idioms of the language and shorter ways to write the same"),
    pack("style/formatting", "layout, whitespace, braces and order"),
    pack("style/documentation", "missing and malformed documentation, license headers and task comments"),
    pack("accessibility/web", "ARIA, roles, focus, labels, landmarks and text alternatives"),
    pack("frameworks/android", "Android lifecycles, views and system services"),
    pack("frameworks/angular", "Angular components, directives and lifecycle hooks"),
    pack("frameworks/react", "React components, hooks, props and JSX"),
    pack("frameworks/vue", "Vue components and their options"),
    pack("frameworks/django", "Django models, forms and views"),
    pack("frameworks/fastapi-flask", "FastAPI and Flask routes, dependencies and test clients"),
    pack("frameworks/data-science", "NumPy, pandas, PyTorch and TensorFlow"),
    pack("frameworks/spring", "Spring applications and callbacks"),
    pack("frameworks/unity", "Unity scripts and their per-frame work"),
];

/// Packs that may have no rule, and why.
pub const MAY_BE_EMPTY: &[(&str, &str)] = &[];

/// The pack with this id.
#[must_use]
pub fn pack_named(id: &str) -> Option<&'static Pack> {
    PACKS.iter().find(|p| p.id == id)
}

/// The theme with this name.
#[must_use]
pub fn theme_named(name: &str) -> Option<&'static Theme> {
    THEMES.iter().find(|t| t.name == name)
}

/// Whether `pattern` names packs: `*`, a theme as `theme/*` or a pack by its id.
#[must_use]
pub fn valid_pattern(pattern: &str) -> bool {
    pattern == "*"
        || pattern.strip_suffix("/*").is_some_and(|theme| theme_named(theme).is_some())
        || pack_named(pattern).is_some()
}

/// A pattern as it is matched: a theme alone stands for all its packs.
///
/// # Errors
///
/// When `key` names no pack and no theme, saying so.
pub fn normalize_pattern(key: &str) -> Result<String, String> {
    if theme_named(key).is_some() {
        return Ok(format!("{key}/*"));
    }
    if valid_pattern(key) {
        Ok(key.to_owned())
    } else {
        Err(format!("`{key}` is not a pack, a theme such as `security` or `security/*`, or `*`"))
    }
}

/// Whether `pattern` selects the pack `id`.
#[must_use]
pub fn pattern_matches(pattern: &str, id: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some("") => true,
        Some(prefix) => id.starts_with(prefix),
        None => pattern == id,
    }
}

/// How specific a pattern is: a pack over a theme over everything.
#[must_use]
pub fn specificity(pattern: &str) -> u8 {
    if pattern == "*" {
        0
    } else if pattern.ends_with("/*") {
        1
    } else {
        2
    }
}

/// The words of one stage of [`classify`]: a rule whose name has one of them as a word,
/// or a phrase of words written with `-`, is in the pack.
pub(crate) struct Stage {
    pub(crate) pack: &'static str,
    pub(crate) words: &'static [&'static str],
}

/// The groups of stages, each tried in its own place in [`classify`].
#[derive(Clone, Copy)]
enum Group {
    Iac,
    Accessibility,
    Frameworks,
    Security,
    Performance,
    Reliability,
    Style,
    Maintainability,
}

const GROUPS: usize = 8;

struct Hit {
    group: Group,
    stage: u8,
    /// The words of a phrase after the first, empty for a single word.
    rest: Vec<&'static str>,
}

/// For each first word of the stages, which stages it may hit.
fn index() -> &'static HashMap<&'static str, Vec<Hit>> {
    static INDEX: OnceLock<HashMap<&'static str, Vec<Hit>>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut index: HashMap<&'static str, Vec<Hit>> = HashMap::new();
        let mut add = |group: Group, stage: usize, words: &'static [&'static str]| {
            for word in words {
                let mut parts = word.split('-');
                let first = parts.next().unwrap_or_default();
                let stage = u8::try_from(stage).expect("fewer than 64 stages in a group");
                index.entry(first).or_default().push(Hit { group, stage, rest: parts.collect() });
            }
        };
        add(Group::Iac, 0, words::IAC);
        add(Group::Accessibility, 0, words::ACCESSIBILITY);
        for (i, (_, _, list)) in words::FRAMEWORKS.iter().enumerate() {
            add(Group::Frameworks, i, list);
        }
        for (group, stages) in [
            (Group::Security, words::SECURITY),
            (Group::Performance, words::PERFORMANCE),
            (Group::Reliability, words::RELIABILITY),
            (Group::Style, words::STYLE),
            (Group::Maintainability, words::MAINTAINABILITY),
        ] {
            for (i, stage) in stages.iter().enumerate() {
                add(group, i, stage.words);
            }
        }
        index
    })
}

/// For each group, the stages the words of `name` hit, as bits.
fn hits(name: &str) -> [u64; GROUPS] {
    let mut found = [0u64; GROUPS];
    let tokens: Vec<&str> = name.split('-').collect();
    let index = index();
    for (at, token) in tokens.iter().enumerate() {
        let Some(list) = index.get(token) else { continue };
        for hit in list {
            let follows = tokens.get(at + 1..at + 1 + hit.rest.len()).is_some_and(|next| next == hit.rest);
            if follows {
                found[hit.group as usize] |= 1 << hit.stage;
            }
        }
    }
    found
}

/// The pack of the first stage of `stages` that `bits` hit.
fn first(stages: &'static [Stage], bits: u64) -> Option<&'static str> {
    (bits != 0).then(|| stages[bits.trailing_zeros() as usize].pack)
}

/// The pack of a rule. Rules nothing places, which [`placed`] finds and a test keeps from
/// being installed, go to the pack of their theme that takes what is left.
#[must_use]
pub fn classify(rule: &RuleInfo) -> &'static Pack {
    let id = placed(rule).unwrap_or("security/configuration");
    pack_named(id).unwrap_or(&PACKS[0])
}

/// The id of the pack that the id and tags of `rule` place it in, `None` for a security
/// rule that no weakness and no word places.
#[must_use]
pub fn placed(rule: &RuleInfo) -> Option<&'static str> {
    let (package, name) = rule.id.split_once(':').unwrap_or(("", rule.id.as_str()));
    let language = package.rsplit('/').next().unwrap_or_default();
    let has = |tag: &str| rule.tags.iter().any(|t| t == tag);
    let weaknesses =
        || rule.tags.iter().filter_map(|t| t.strip_prefix("cwe-")).filter_map(|n| n.parse::<u32>().ok());
    let by_weakness = || {
        weaknesses()
            .find_map(|n| words::SECURITY_CWE.iter().find(|(_, list)| list.contains(&n)).map(|(p, _)| *p))
    };
    if has("secrets") {
        return Some("security/secrets");
    }
    if let Some((_, pack)) = words::EXCEPTIONS.iter().find(|(n, _)| *n == name) {
        return Some(pack);
    }
    let bits = hits(name);
    let at = |group: Group| bits[group as usize];
    let area = crate::Area::of_tags(&rule.tags);
    let reliability = area == crate::Area::Reliability
        || ["resource", "reliability", "async", "unsafe", "serde"].iter().any(|t| has(t));
    if area == crate::Area::Security {
        if at(Group::Iac) != 0 {
            return Some("security/iac");
        }
        // The settings of infrastructure that no weakness or word places are about the
        // infrastructure itself; those of CI workflows, about the supply chain.
        return by_weakness().or_else(|| first(words::SECURITY, at(Group::Security))).or(match language {
            "terraform" | "kubernetes" | "compose" | "dockerfile" => Some("security/iac"),
            "actions" => Some("security/configuration"),
            _ => None,
        });
    }
    if has("android") {
        return Some("frameworks/android");
    }
    let frameworks = at(Group::Frameworks);
    if let Some((pack, _, _)) = words::FRAMEWORKS
        .iter()
        .enumerate()
        .find(|(i, (_, lang, _))| frameworks & (1 << i) != 0 && *lang == language)
        .map(|(_, f)| f)
    {
        return Some(pack);
    }
    if has("accessibility") || (matches!(language, "ts" | "html") && at(Group::Accessibility) != 0) {
        return Some("accessibility/web");
    }
    if has("test") {
        return Some("maintainability/tests");
    }
    if has("seo") {
        return Some("maintainability/seo");
    }
    if area == crate::Area::Performance {
        return Some(first(words::PERFORMANCE, at(Group::Performance)).unwrap_or("performance/algorithmic"));
    }
    if reliability {
        if let Some(pack) = by_weakness() {
            return Some(pack);
        }
        if has("concurrency") || has("async") {
            return Some("reliability/concurrency");
        }
        if has("resources") || has("resource") {
            return Some("reliability/resources");
        }
        return Some(first(words::RELIABILITY, at(Group::Reliability)).unwrap_or("reliability/logic"));
    }
    // The first stage of reliability holds the words of tests.
    let tests = at(Group::Reliability) & 1 != 0;
    if has("style") {
        if tests {
            return Some("maintainability/tests");
        }
        return Some(first(words::STYLE, at(Group::Style)).unwrap_or("style/conventions"));
    }
    if tests {
        return Some("maintainability/tests");
    }
    Some(first(words::MAINTAINABILITY, at(Group::Maintainability)).unwrap_or("maintainability/design"))
}

/// A named selection of packs, depth and tier for one use, such as the hook of an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: &'static str,
    pub description: &'static str,
    /// The tier when `tx0.toml` does not set one.
    pub tier: Option<Tier>,
    /// The deepest rules that run when `[depth]` does not say.
    pub depth: Option<Depth>,
    /// Entries as in `[packs]`, below those of `tx0.toml`.
    pub packs: &'static [(&'static str, Option<Selection>, Option<Depth>)],
}

pub const PROFILES: &[Profile] = &[
    Profile {
        name: "agent",
        description: "for the hooks of coding agents in projects with deeper rules: every pack, at one file \
                      and the project's declarations, nothing that follows values across files",
        tier: None,
        depth: Some(Depth::Project),
        // No pack is left out: what an agent writes is checked for everything that a check
        // reports at the end, only without the rules that cost the most.
        packs: &[],
    },
    Profile {
        name: "ci",
        description: "for continuous integration: the recommended tier at every depth",
        tier: Some(Tier::Recommended),
        depth: Some(Depth::Deep),
        packs: &[("security/*", None, Some(Depth::Deep)), ("reliability/*", None, Some(Depth::Deep))],
    },
    // Each profile runs at least the rules of the one before it, for the same tx0.toml:
    // agent, no profile, ci, audit.
    Profile {
        name: "audit",
        description: "for a security review: what ci runs, and every security rule at every depth",
        tier: Some(Tier::Recommended),
        depth: Some(Depth::Deep),
        packs: &[
            ("security/*", Some(Selection::Tier(Tier::All)), Some(Depth::Deep)),
            ("reliability/*", None, Some(Depth::Deep)),
        ],
    },
];

/// The profile with this name.
#[must_use]
pub fn profile_named(name: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|p| p.name == name)
}

/// The weaknesses of the OWASP Top 10 of 2021, by category.
const OWASP_TOP_10: &[u32] = &[
    // A01 broken access control
    22, 23, 35, 59, 200, 201, 219, 264, 275, 276, 284, 285, 352, 359, 377, 402, 425, 441, 497, 538, 540, 548,
    552, 566, 601, 639, 651, 668, 706, 862, 863, 913, 922, 1275, // A02 cryptographic failures
    259, 261, 296, 310, 319, 321, 322, 323, 324, 325, 326, 327, 328, 329, 330, 331, 335, 336, 337, 338, 340,
    347, 523, 720, 757, 759, 760, 780, 818, 916, // A03 injection
    20, 74, 75, 77, 78, 79, 80, 83, 87, 88, 89, 90, 91, 93, 94, 95, 96, 97, 98, 99, 100, 113, 116, 138, 184,
    470, 471, 564, 610, 643, 644, 652, 917, // A04 insecure design
    73, 183, 209, 213, 235, 256, 257, 266, 269, 280, 311, 312, 313, 316, 419, 430, 434, 444, 451, 472, 501,
    522, 525, 539, 579, 598, 602, 642, 646, 650, 653, 656, 657, 799, 807, 840, 841, 927, 1021, 1173,
    // A05 security misconfiguration
    2, 11, 13, 15, 16, 260, 315, 520, 526, 537, 541, 547, 611, 614, 756, 776, 942, 1004, 1032, 1174,
    // A06 vulnerable and outdated components
    937, 1035, 1104, // A07 identification and authentication failures
    255, 287, 288, 290, 294, 295, 297, 300, 302, 304, 306, 307, 346, 384, 521, 613, 620, 640, 798, 940, 1216,
    // A08 software and data integrity failures
    345, 353, 426, 494, 502, 565, 784, 829, 830, 915, // A09 security logging and monitoring failures
    117, 223, 532, 778, // A10 server-side request forgery
    918,
];

/// The CWE Top 25 Most Dangerous Software Weaknesses of 2024.
const CWE_TOP_25: &[u32] = &[
    79, 787, 89, 352, 22, 125, 78, 416, 862, 434, 94, 20, 77, 287, 269, 502, 200, 863, 918, 119, 476, 798,
    190, 400, 306,
];

/// The presets tx0 brings: rules by the weaknesses of a published list.
#[must_use]
pub fn builtin_presets() -> Vec<Preset> {
    let tags = |list: &[u32]| list.iter().map(|n| format!("cwe-{n}")).collect();
    vec![
        Preset {
            name: "owasp-top-10".into(),
            tag_prefixes: vec!["owasp-".into()],
            tags: tags(OWASP_TOP_10),
            description: "the weaknesses of the OWASP Top 10 (2021)".into(),
        },
        Preset {
            name: "cwe-top-25".into(),
            tag_prefixes: Vec::new(),
            tags: tags(CWE_TOP_25),
            description: "the CWE Top 25 Most Dangerous Software Weaknesses (2024)".into(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Level;

    fn rule(id: &str, tags: &[&str]) -> RuleInfo {
        RuleInfo {
            id: id.into(),
            tier: Tier::Default,
            level: Level::Warning,
            tags: tags.iter().map(|t| (*t).to_owned()).collect(),
            params: Vec::new(),
            summary: String::new(),
            version: 1,
            depth: Depth::Fast,
        }
    }

    #[test]
    fn rules_are_placed_by_weakness_and_words() {
        let at = |id: &str, tags: &[&str]| placed(&rule(id, tags));
        assert_eq!(at("tx0/go:sql-from-strings", &["security", "cwe-89"]), Some("security/injection"));
        assert_eq!(at("tx0/java:anything", &["security", "cwe-22"]), Some("security/path-traversal"));
        assert_eq!(
            at("tx0/c:unbounded-string-copy", &["security", "cwe-120"]),
            Some("reliability/memory-safety")
        );
        assert_eq!(at("tx0/python:public-storage-bucket", &["security"]), Some("security/iac"));
        assert_eq!(at("tx0/python:no-idea", &["security"]), None);
        assert_eq!(at("tx0/secrets:aws-key", &["security", "secrets", "cwe-798"]), Some("security/secrets"));
        assert_eq!(at("tx0/go:nil-map-write", &["bug"]), Some("reliability/null-safety"));
        assert_eq!(at("tx0/go:double-lock", &["bug", "concurrency"]), Some("reliability/concurrency"));
        assert_eq!(at("tx0/go:self-assignment", &["bug"]), Some("reliability/logic"));
        assert_eq!(at("tx0/java:method-naming", &["style"]), Some("style/naming"));
        assert_eq!(at("tx0/java:trailing-whitespace", &["style"]), Some("style/formatting"));
        assert_eq!(
            at("tx0/java:cognitive-complexity", &["maintainability"]),
            Some("maintainability/complexity")
        );
        assert_eq!(at("tx0/ts:conditional-hook-call", &["bug"]), Some("frameworks/react"));
        assert_eq!(at("tx0/go:conditional-hook-call", &["bug"]), Some("reliability/api-misuse"));
        assert_eq!(at("tx0/ts:img-without-alt", &["maintainability"]), Some("accessibility/web"));
        assert_eq!(at("tx0/java:regex-compiled-in-loop", &["performance"]), Some("performance/regex"));
        assert_eq!(at("tx0/go:dangling-else", &["bug"]), Some("reliability/control-flow"));
        // A phrase matches whole words only.
        assert_eq!(at("tx0/c:reset-length", &["bug"]), Some("reliability/collections"));
        // A pattern that backtracks on input is a denial of service, and a test in a
        // condition or a type assertion is not one of a unit test.
        let input = ["bug", "security", "cwe-1333"];
        assert_eq!(at("tx0/ts:regex-backtracking-on-input", &input), Some("security/denial-of-service"));
        assert_eq!(at("tx0/ts:regex-exponential-backtracking", &input), Some("performance/regex"));
        assert_eq!(at("tx0/ts:nan-equality-test", &["bug"]), Some("reliability/equality"));
        assert_eq!(at("tx0/ts:membership-test-misuse", &["bug"]), Some("reliability/logic"));
        assert_eq!(at("tx0/python:length-sign-test", &["bug"]), Some("reliability/collections"));
        assert_eq!(at("tx0/go:shadowed-assertion-else", &["bug"]), Some("reliability/logic"));
        assert_eq!(at("tx0/ts:focused-test", &["bug"]), Some("maintainability/tests"));
    }

    #[test]
    fn every_pack_named_in_the_tables_exists() {
        let named = words::SECURITY_CWE
            .iter()
            .map(|(p, _)| *p)
            .chain(words::FRAMEWORKS.iter().map(|(p, _, _)| *p))
            .chain(words::EXCEPTIONS.iter().map(|(_, p)| *p))
            .chain(
                [
                    words::SECURITY,
                    words::PERFORMANCE,
                    words::RELIABILITY,
                    words::STYLE,
                    words::MAINTAINABILITY,
                ]
                .iter()
                .flat_map(|stages| stages.iter().map(|s| s.pack)),
            );
        for id in named {
            assert!(pack_named(id).is_some(), "{id} is not a pack");
        }
        for pack in PACKS {
            assert!(theme_named(pack.theme()).is_some(), "{} has no theme", pack.id);
        }
        for profile in PROFILES {
            for (pattern, _, _) in profile.packs {
                assert!(valid_pattern(pattern), "{pattern} of {}", profile.name);
            }
        }
    }

    #[test]
    fn patterns() {
        assert!(valid_pattern("*") && valid_pattern("security/*") && valid_pattern("security/injection"));
        assert!(!valid_pattern("security") && !valid_pattern("nothing/*") && !valid_pattern("security/x"));
        assert!(pattern_matches("*", "style/naming"));
        assert!(pattern_matches("style/*", "style/naming"));
        assert!(!pattern_matches("style/*", "security/injection"));
        assert!(pattern_matches("style/naming", "style/naming"));
        assert!(
            specificity("*") < specificity("style/*") && specificity("style/*") < specificity("style/naming")
        );
        assert_eq!(Selection::parse("off"), Some(Selection::Off));
        assert!(Selection::Tier(Tier::Recommended).includes(Tier::Default));
        assert!(!Selection::Tier(Tier::Recommended).includes(Tier::Strict));
        assert!(Depth::Fast < Depth::Project && Depth::Project < Depth::Deep);
    }
}
