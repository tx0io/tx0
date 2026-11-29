//! The metadata of one rule: id, summary, tags, area, tier, level, documentation, and the
//! declared safety of its fixes, as far as they can be checked without running it.

use tx0_config::{Area, Level, ParamValue, RuleInfo, Tier};

use super::{Audited, Problem};

/// Tags that say what kind of problem a rule finds. Every rule has at least one.
pub(crate) const KINDS: &[&str] = &["bug", "security", "performance", "style", "smell", "maintainability"];

/// Tags that refine a kind or name the topic of a rule: a platform, a library or the
/// part of a language it is about.
const REFINEMENTS: &[&str] =
    &["concurrency", "resources", "deprecated", "secrets", "android", "test", "async", "unsafe", "serde"];

/// Names of other analyzers, linters and formatters, stored in ROT13 (see `rot13`). A summary
/// says what a rule finds in its own words and does not lean on another tool's catalog.
const PRODUCTS: &[&str] = &[
    "fbane",
    "fbanedhor",
    "fbaneyvag",
    "rfyvag",
    "gfyvag",
    "wfuvag",
    "wfyvag",
    "ovbzr",
    "cerggvre",
    "clyvag",
    "synxr8",
    "clsynxrf",
    "clpbqrfglyr",
    "ehss",
    "onaqvg",
    "zlcl",
    "clevtug",
    "czq",
    "fcbgohtf",
    "svaqohtf",
    "purpxfglyr",
    "reebecebar",
    "tbynatpv",
    "fgngvppurpx",
    "tbfrp",
    "erivir",
    "tbyvag",
    "tbpevgvp",
    "frzterc",
    "pbqrdy",
    "pbirevgl",
    "pccpurpx",
    "pynat-gvql",
    "xybpjbex",
    "sbegvsl",
    "purpxznek",
    "falx",
    "irenpbqr",
    "qrrcfbhepr",
    "pbqnpl",
    "pyvccl",
    "vasre",
];

/// Decodes one entry of `PRODUCTS`.
fn rot13(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'a'..='m' => (c as u8 + 13) as char,
            'n'..='z' => (c as u8 - 13) as char,
            _ => c,
        })
        .collect()
}

/// Words a summary must not start with: a summary describes what is found, it does not
/// give an order.
const IMPERATIVES: &[&str] = &[
    "avoid", "use", "prefer", "do", "don't", "never", "always", "remove", "replace", "should", "must", "make",
];

/// Words in an id or summary that only a rule about security uses.
const SECURITY_WORDS: &[&str] = &[
    "xss",
    "csrf",
    "credential",
    "password",
    "cipher",
    "tls",
    "ssl",
    "certificate",
    "deserializ",
    "traversal",
    "xxe",
    "ssrf",
    "secret",
];

pub(crate) fn check(rule: &Audited<'_>) -> Vec<Problem> {
    let info = rule.rule.info();
    let mut out = Vec::new();
    let mut add = |message: String| out.push(Problem::new(&info.id, "metadata", message));
    if let Some(problem) = id_problem(&info.id, rule.spec.key) {
        add(problem);
    }
    for problem in summary_problems(&info.summary) {
        add(problem);
    }
    for problem in tag_problems(info) {
        add(problem);
    }
    for problem in tier_problems(info) {
        add(problem);
    }
    match &rule.definition {
        None if rule.spec.is_table_row() => {}
        None => add("no `info(` call names the rule in the source of its pack".into()),
        Some(definition) => {
            if let Some(problem) = doc_problem(&definition.doc) {
                add(format!("{problem} ({})", definition.file));
            }
        }
    }
    out
}

/// What is wrong with an id, if anything: `tx0/<pack>:` and lowercase words joined by
/// single hyphens, at most 48 characters in all.
pub(crate) fn id_problem(id: &str, pack: &str) -> Option<String> {
    let prefix = format!("tx0/{pack}:");
    let Some(name) = id.strip_prefix(&prefix) else {
        return Some(format!("the id does not start with `{prefix}`"));
    };
    let words_ok = !name.is_empty()
        && name
            .split('-')
            .all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
        && name.as_bytes()[0].is_ascii_lowercase();
    if !words_ok {
        return Some("the name is not lowercase words joined by single hyphens".into());
    }
    (id.len() > 48).then(|| format!("the id is {} characters long, more than 48", id.len()))
}

/// `text` without the parts in backticks, which quote code and may contain anything.
fn prose(text: &str) -> String {
    text.split('`').step_by(2).collect::<Vec<_>>().join(" ")
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '\'')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
}

/// What is wrong with a summary: it must be one sentence of lowercase prose without a
/// final period, without dashes, without the names of other analyzers, and not an order.
pub(crate) fn summary_problems(summary: &str) -> Vec<String> {
    let mut out = Vec::new();
    if summary.trim().is_empty() {
        return vec!["the summary is empty".into()];
    }
    if summary != summary.trim() {
        out.push("the summary has spaces around it".into());
    }
    // A name such as `MD5`, `JavaScript` or `URL` keeps its capitals; an ordinary word does not.
    let mut letters = summary.split_whitespace().next().unwrap_or("").chars();
    if letters.next().is_some_and(char::is_uppercase) && letters.all(char::is_lowercase) {
        out.push("the summary starts with a capital letter".into());
    }
    if summary.ends_with('.') {
        out.push("the summary ends with a period".into());
    }
    let text = prose(summary);
    if [". ", "; ", "! ", "? "].iter().any(|s| text.contains(s)) || text.trim_end().ends_with(['!', '?']) {
        out.push("the summary is more than one sentence".into());
    }
    if text.contains('—') || text.contains('–') || text.contains(" - ") || text.contains("--") {
        out.push("the summary contains a dash".into());
    }
    if summary.chars().count() > 140 {
        out.push(format!("the summary is {} characters long, more than 140", summary.chars().count()));
    }
    for word in words(&text) {
        if PRODUCTS.iter().any(|p| rot13(p) == word) {
            out.push(format!("the summary names another tool, `{word}`"));
        }
    }
    if let Some(word) = words(&text).next()
        && IMPERATIVES.contains(&word.as_str())
    {
        out.push(format!("the summary is an order, starting with `{word}`"));
    }
    out
}

/// What is wrong with the tags: every tag is known, none repeats, there is a kind, and the
/// kinds do not contradict each other or the words of the rule.
pub(crate) fn tag_problems(info: &RuleInfo) -> Vec<String> {
    let mut out = Vec::new();
    let tags: Vec<&str> = info.tags.iter().map(String::as_str).collect();
    for (i, tag) in tags.iter().enumerate() {
        let cwe =
            tag.strip_prefix("cwe-").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        let owasp = tag
            .strip_prefix("owasp-a")
            .is_some_and(|n| n.len() == 2 && n.bytes().all(|b| b.is_ascii_digit()));
        if !(KINDS.contains(tag) || REFINEMENTS.contains(tag) || cwe || owasp) {
            out.push(format!("the tag `{tag}` is not one of the known tags"));
        }
        if tags[..i].contains(tag) {
            out.push(format!("the tag `{tag}` is given twice"));
        }
    }
    let has = |t: &str| tags.contains(&t);
    if !tags.iter().any(|t| KINDS.contains(t)) && !has("concurrency") && !has("resources") {
        out.push(format!("no tag says what kind of problem the rule finds (one of {})", KINDS.join(", ")));
    }
    if has("style") && (has("bug") || has("security")) {
        out.push("a rule is tagged both `style` and `bug` or `security`".into());
    }
    let area = info.area();
    if area == Area::Security && !tags.iter().any(|t| t.starts_with("cwe-")) {
        out.push("a security rule has no `cwe-` tag for the weakness it finds".into());
    }
    let text = format!("{} {}", info.id, prose(&info.summary)).to_lowercase();
    if area != Area::Security
        && let Some(word) = SECURITY_WORDS.iter().find(|w| text.contains(*w))
    {
        out.push(format!("the rule speaks of `{word}` but its area is {}, not security", area.as_str()));
    }
    out
}

/// Whether a rule measures size or complexity against a configured limit.
pub(crate) fn is_metric(info: &RuleInfo) -> bool {
    info.params.iter().any(|p| matches!(p.default, ParamValue::Integer(_)))
        && info.tags.iter().any(|t| t == "maintainability")
}

/// What is wrong with the tier and the level: style and metric rules are opinions and live
/// in `all`; rules that find bugs or weaknesses never do. An error is kept for rules that
/// find bugs or weaknesses, a note for rules that do not.
pub(crate) fn tier_problems(info: &RuleInfo) -> Vec<String> {
    let mut out = Vec::new();
    let has = |t: &str| info.tags.iter().any(|x| x == t);
    let area = info.area();
    if (has("style") || is_metric(info)) && info.tier != Tier::All {
        let what = if has("style") { "a style rule" } else { "a metric rule" };
        out.push(format!("{what} is in tier `{}`, not `all`", info.tier));
    }
    if matches!(area, Area::Security | Area::Reliability) && info.tier == Tier::All {
        out.push(format!("a rule of area {} is in tier `all`, where nobody sees it", area.as_str()));
    }
    match info.level {
        Level::Off => {
            out.push("the default level is `off`; a rule that is off by default belongs in a tier".into());
        }
        Level::Error if !matches!(area, Area::Security | Area::Reliability) => {
            out.push(format!("the level is `error` for a rule of area {}", area.as_str()));
        }
        Level::Note if matches!(area, Area::Security | Area::Reliability) => {
            out.push(format!("the level is `note` for a rule of area {}", area.as_str()));
        }
        _ => {}
    }
    out
}

/// What is wrong with the documentation of a rule: it must exist and say both what the
/// rule finds and why that matters, which takes more than a line.
pub(crate) fn doc_problem(doc: &str) -> Option<String> {
    if doc.is_empty() {
        return Some("the rule's type has no documentation comment".into());
    }
    let text = prose(doc);
    let length = text.split_whitespace().count();
    (length < 16)
        .then(|| format!("the documentation has {length} words, too few to say what the rule finds and why"))
}

#[cfg(test)]
mod tests {
    use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};

    use super::{doc_problem, id_problem, summary_problems, tag_problems, tier_problems};

    fn info(tier: Tier, level: Level, tags: &[&str]) -> RuleInfo {
        RuleInfo {
            id: "tx0/go:x".into(),
            tier,
            level,
            tags: tags.iter().map(|t| (*t).to_owned()).collect(),
            params: Vec::new(),
            summary: "a value is assigned to itself".into(),
            version: 1,
            depth: tx0_config::Depth::Fast,
        }
    }

    #[test]
    fn ids_are_lowercase_words_in_their_pack() {
        assert_eq!(id_problem("tx0/go:self-assignment", "go"), None);
        assert_eq!(id_problem("tx0/go:utf8-bom", "go"), None);
        for bad in ["tx0/go:Self", "tx0/go:a--b", "tx0/go:-a", "tx0/go:a_b", "tx0/go:", "tx0/go:1a"] {
            assert!(id_problem(bad, "go").is_some(), "{bad}");
        }
        assert!(id_problem("tx0/python:x", "go").unwrap().contains("tx0/go:"));
        assert!(id_problem(&format!("tx0/go:{}", "a".repeat(50)), "go").is_some());
    }

    #[test]
    fn summaries_are_one_sentence_of_own_words() {
        assert!(summary_problems("a value is assigned to itself").is_empty());
        assert!(summary_problems("`x -- y` is written, or `a; b`").is_empty(), "code may contain anything");
        let problem = |s: &str| summary_problems(s).join("; ");
        assert!(problem("").contains("empty"));
        assert!(problem("A value").contains("capital"));
        assert!(
            summary_problems("MD5 is used").is_empty() && summary_problems("JavaScript is on").is_empty()
        );
        assert!(problem("a value.").contains("period"));
        assert!(problem("a value. another").contains("one sentence"));
        assert!(problem("a value — another").contains("dash"));
        assert!(problem("a value - another").contains("dash"));
        let tool = super::rot13(super::PRODUCTS[3]);
        assert!(problem(&format!("what {tool} calls no-self-assign")).contains(&tool));
        assert!(problem("avoid assigning a value to itself").contains("order"));
        assert!(problem(&"a ".repeat(80)).contains("long"));
    }

    #[test]
    fn tags_are_known_and_agree() {
        assert!(tag_problems(&info(Tier::Default, Level::Warning, &["bug"])).is_empty());
        assert!(
            tag_problems(&info(Tier::Default, Level::Warning, &["security", "cwe-89", "owasp-a03"]))
                .is_empty()
        );
        let problem = |tags: &[&str]| tag_problems(&info(Tier::Default, Level::Warning, tags)).join("; ");
        assert!(problem(&["bugs"]).contains("not one of the known"));
        assert!(problem(&["bug", "bug"]).contains("twice"));
        assert!(problem(&["cwe-89"]).contains("no tag says"));
        assert!(problem(&["style", "bug"]).contains("both"));
        assert!(problem(&["security"]).contains("cwe-"));
        let mut password = info(Tier::Default, Level::Warning, &["bug"]);
        password.summary = "a password is written into the source".into();
        assert!(tag_problems(&password).join("").contains("password"));
    }

    #[test]
    fn tiers_and_levels_follow_the_area() {
        assert!(tier_problems(&info(Tier::Default, Level::Error, &["bug"])).is_empty());
        assert!(tier_problems(&info(Tier::All, Level::Warning, &["style"])).is_empty());
        let problem = |tier, level, tags: &[&str]| tier_problems(&info(tier, level, tags)).join("; ");
        assert!(problem(Tier::Strict, Level::Warning, &["style"]).contains("style rule"));
        assert!(problem(Tier::All, Level::Warning, &["bug"]).contains("tier `all`"));
        assert!(problem(Tier::Default, Level::Error, &["smell"]).contains("`error`"));
        assert!(problem(Tier::Default, Level::Note, &["security", "cwe-1"]).contains("`note`"));
        assert!(problem(Tier::Default, Level::Off, &["bug"]).contains("`off`"));
        let mut metric = info(Tier::Recommended, Level::Warning, &["maintainability"]);
        metric.params.push(Param {
            name: "max".into(),
            default: ParamValue::Integer(3),
            description: String::new(),
        });
        assert!(tier_problems(&metric).join("").contains("metric rule"));
    }

    #[test]
    fn documentation_says_what_and_why() {
        assert!(doc_problem("").is_some());
        assert!(doc_problem("`x = x`: does nothing.").is_some());
        let enough = "`x = x`: an assignment of a variable to itself does nothing, and usually stands for an \
                      assignment to something else.";
        assert_eq!(doc_problem(enough), None);
    }
}
