//! What `tx0 ui` says in words: a rule's name as a title, why a finding matters, what a fix
//! does, and the languages tx0 can check. The interface is meant to be understood without
//! knowing tx0, so these texts avoid its terms where plain ones exist.

use tx0_check::Checker;
use tx0_config::{RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Severity};

/// A rule's name as a title: `tx0/go:self-assignment` as `Self assignment`.
pub(crate) fn rule_title(rule: &str) -> String {
    let name = rule.rsplit(':').next().unwrap_or(rule);
    let name = name.rsplit('/').next().unwrap_or(name);
    let mut out = String::with_capacity(name.len());
    for (i, c) in name.chars().enumerate() {
        match c {
            '-' | '_' => out.push(' '),
            c if i == 0 => out.extend(c.to_uppercase()),
            c => out.push(c),
        }
    }
    out
}

/// `text` as a sentence: a capital at the start and a full stop at the end.
pub(crate) fn sentence(text: &str) -> String {
    let text = text.trim();
    let mut chars = text.chars();
    let Some(first) = chars.next() else { return String::new() };
    let mut out: String = first.to_uppercase().collect();
    out.push_str(chars.as_str());
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    out
}

/// A language's name as people write it.
pub(crate) fn language_name(name: &str) -> String {
    match name {
        "c" => "C".into(),
        "csharp" => "C#".into(),
        "php" => "PHP".into(),
        "rust" => "Rust".into(),
        "go" => "Go".into(),
        "java" => "Java".into(),
        "kotlin" => "Kotlin".into(),
        "cpp" => "C++".into(),
        "sql" => "SQL".into(),
        other if other.starts_with("sql-") => "SQL".into(),
        "python" => "Python".into(),
        "javascript" => "JavaScript".into(),
        "typescript" | "tsx" => "TypeScript".into(),
        "yaml" => "YAML".into(),
        "json" => "JSON".into(),
        "hcl" => "Terraform".into(),
        "html" => "HTML".into(),
        "css" => "CSS".into(),
        "scss" => "SCSS".into(),
        "less" => "Less".into(),
        "xml" => "XML".into(),
        other => {
            let mut chars = other.chars();
            chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
        }
    }
}

/// The languages tx0 checks, with their file name extensions, for the empty state.
pub(crate) fn supported_languages(checker: &Checker) -> String {
    let mut names: Vec<String> = Vec::new();
    let mut extensions: Vec<String> = Vec::new();
    for pack in checker.packs() {
        let name = language_name(pack.language.name);
        if !names.contains(&name) {
            names.push(name);
        }
        // Files taken by their first line `#!` have no extension to name.
        for e in pack.extensions.iter().filter(|e| **e != tx0_rule::FIRST_LINE) {
            // Entries that start with an uppercase letter are file names, such as Dockerfile.
            let e = if e.starts_with(char::is_uppercase) { (*e).to_owned() } else { format!(".{e}") };
            if !extensions.contains(&e) {
                extensions.push(e);
            }
        }
    }
    names.sort();
    format!("{} ({})", names.join(", "), extensions.join(" "))
}

/// A level in words, as a noun with its article left out: "Warning".
pub(crate) fn level(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "Error",
        Severity::Warning => "Warning",
        Severity::Note => "Note",
    }
}

/// Why a finding of `rule` matters, in one or two sentences, from the rule's tags, level
/// and tier.
pub(crate) fn why_it_matters(rule: Option<&RuleInfo>, severity: Severity) -> String {
    let Some(rule) = rule else {
        return "A suppression comment that does not work hides nothing, or hides more than it should."
            .into();
    };
    let has = |tag: &str| rule.tags.iter().any(|t| t == tag);
    let cwe = rule.tags.iter().find_map(|t| t.strip_prefix("cwe-")).map(|n| format!(" (CWE-{n})"));
    let first = if has("security") {
        format!("An attacker may be able to use this{}.", cwe.unwrap_or_default())
    } else if has("bug") {
        "The code probably does not do what it was meant to do.".into()
    } else if has("concurrency") {
        "Code running at the same time can race or block each other here.".into()
    } else if has("resources") {
        "Files, connections or memory may not be given back.".into()
    } else if has("performance") {
        "The code does more work, or holds more memory, than it needs to.".into()
    } else if has("deprecated") {
        "It relies on something that is going away.".into()
    } else if has("maintainability") || has("smell") {
        "The code works, but it is harder to read and to change than it needs to be.".into()
    } else if has("style") {
        "A matter of consistent style; the code works either way.".into()
    } else {
        match severity {
            Severity::Error => "This is very likely a mistake.".into(),
            Severity::Warning => "This is often a mistake.".into(),
            Severity::Note => "Worth a look; it may be fine as it is.".into(),
        }
    };
    let second = match rule.tier {
        Tier::Default => "tx0 reports it by default.",
        Tier::Recommended => "Most projects want it fixed.",
        Tier::Strict | Tier::All => "Some teams turn this check off.",
    };
    format!("{first} {second}")
}

/// What applying a fix does, in words, with whether it is safe.
pub(crate) fn fix_kind(applicability: Option<Applicability>) -> &'static str {
    match applicability {
        Some(Applicability::Safe) => "Safe automatic fix: it does not change what the code does.",
        Some(Applicability::Unsafe) => {
            "Automatic fix that needs a look: it may change what the code does, so tx0 asks first."
        }
        Some(Applicability::Suggestion) => "A suggested change to finish by hand.",
        None => "No automatic fix. Change the code, or suppress the finding with a reason.",
    }
}

#[cfg(test)]
mod tests {
    use super::{rule_title, sentence, why_it_matters};
    use tx0_config::{Level, RuleInfo, Tier};
    use tx0_diagnostics::Severity;

    #[test]
    fn titles_and_sentences() {
        assert_eq!(rule_title("tx0/go:self-assignment"), "Self assignment");
        assert_eq!(rule_title("tx0/python:is-literal"), "Is literal");
        assert_eq!(sentence("a value is assigned to itself"), "A value is assigned to itself.");
        assert_eq!(sentence("Done?"), "Done?");
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn why_from_tags_and_tier() {
        let mut rule = RuleInfo {
            id: "tx0/go:x".into(),
            tier: Tier::Default,
            level: Level::Warning,
            tags: vec!["security".into(), "cwe-89".into()],
            params: Vec::new(),
            summary: "s".into(),
            version: 1,
            depth: tx0_config::Depth::Fast,
        };
        assert_eq!(
            why_it_matters(Some(&rule), Severity::Warning),
            "An attacker may be able to use this (CWE-89). tx0 reports it by default."
        );
        rule.tags = vec!["style".into()];
        rule.tier = Tier::Strict;
        assert!(why_it_matters(Some(&rule), Severity::Note).starts_with("A matter of consistent style"));
    }
}
