//! How the rules relate to each other: no two rules of a pack for one concept, and one name
//! for a concept in every pack that has it.

use std::collections::BTreeSet;

use super::{Audited, Problem};

/// Names of concepts that more than one pack has, with names other packs once used for
/// them. A rule whose name is in the list of another must take the name in front.
///
/// Metrics follow one scheme: `long-` for a length, `too-many-` for a count, `deep-` for a
/// depth and `-complexity` for a computed measure.
pub(crate) const CONCEPTS: &[(&str, &[&str])] = &[
    ("identical-operands", &["same-operands", "identical-operand", "duplicate-operands"]),
    ("self-assignment", &["assign-to-self", "self-assign", "assignment-to-self"]),
    ("duplicate-condition", &["repeated-condition", "duplicate-conditions", "same-condition"]),
    (
        "sql-built-from-strings",
        &["sql-formatting", "sql-string-building", "query-from-strings", "sql-injection"],
    ),
    ("bool-literal-comparison", &["boolean-literal-comparison", "compare-to-true-false"]),
    ("boolean-ternary", &["redundant-boolean-conditional"]),
    ("boolean-return-if", &["if-return-bool", "boolean-return-wrapped"]),
    ("commented-out-code", &["code-in-comment", "disabled-code-comment"]),
    ("todo-comment", &["task-comment"]),
    ("else-if-without-else", &["if-chain-without-else"]),
    ("wrong-loop-direction", &["loop-counter-wrong-direction"]),
    ("hardcoded-credential", &["hardcoded-password"]),
    ("predictable-secret", &["predictable-random-secret", "insecure-random"]),
    ("finally-jump", &["unsafe-finally", "finally-control-flow"]),
    ("format-arguments", &["printf", "percent-format"]),
    ("nested-switch", &["switch-in-case", "switch-in-switch"]),
    ("identical-functions", &["duplicate-function-body", "identical-function-bodies"]),
    ("repeated-string-literal", &["duplicate-string-literal", "duplicate-string"]),
    ("duplicate-import", &["duplicate-import-source"]),
    ("duplicate-key", &["duplicate-dict-key"]),
    ("unused-variable", &["unused-local-variable", "dead-local-variable"]),
    ("long-function", &["function-length", "long-function-body", "long-method"]),
    ("long-file", &["file-length"]),
    ("long-line", &["line-length"]),
    ("long-case-clause", &["long-case"]),
    ("deep-nesting", &["nesting-depth"]),
    ("too-many-parameters", &["long-parameter-list", "parameter-count"]),
    ("too-many-returns", &["return-count"]),
    ("too-many-cases", &["large-switch", "switch-case-count", "case-count"]),
    ("too-many-locals", &["local-variable-count"]),
    ("too-many-fields", &["field-count", "struct-field-count", "many-instance-attributes"]),
    ("too-many-methods", &["method-count"]),
    ("too-many-members", &["class-member-count"]),
    ("cyclomatic-complexity", &["high-complexity", "branch-count"]),
    ("nesting-weighted-complexity", &["cognitive-complexity", "tangled-function"]),
    (
        "complex-condition",
        &[
            "boolean-expression-complexity",
            "long-boolean-expression",
            "boolean-complexity",
            "logical-operator-count",
        ],
    ),
    ("class-naming", &["class-name-style"]),
    ("function-naming", &["function-name-style"]),
    ("method-naming", &["method-name-style"]),
    ("variable-naming", &["variable-name-style", "local-naming"]),
    ("parameter-naming", &["parameter-name-style"]),
    ("module-naming", &["module-name-style"]),
    ("class-attribute-naming", &["class-attribute-name-style"]),
];

/// Pairs of rules in one pack whose names or summaries are alike but which find different
/// things, each with what tells them apart.
pub(crate) const DISTINCT: &[(&str, &str, &str)] = &[
    ("tx0/java:equals-without-hashcode", "tx0/java:hashcode-without-equals", "the method that is missing"),
    ("tx0/c:default-not-last", "tx0/c:switch-without-default", "a `default` in the wrong place, or none"),
    ("tx0/python:class-naming", "tx0/python:function-naming", "the kind of name"),
    ("tx0/python:class-naming", "tx0/python:method-naming", "the kind of name"),
    ("tx0/python:function-naming", "tx0/python:method-naming", "the kind of name"),
    (
        "tx0/python:method-naming",
        "tx0/ts:function-naming",
        "the TypeScript rule names functions and methods alike",
    ),
];

/// Words left out when summaries are compared.
const STOP: &[&str] = &[
    "a", "an", "the", "of", "is", "are", "to", "in", "on", "or", "and", "with", "that", "which", "it", "its",
    "be", "by", "for", "as", "than", "from", "at", "this", "has", "have", "not", "no",
];

fn words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| !w.is_empty() && !STOP.contains(&w.as_str()))
        .collect()
}

/// How alike two sets of words are, from 0 to 1.
fn likeness(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    let shared = a.intersection(b).count();
    let all = a.union(b).count();
    if all == 0 {
        0.0
    } else {
        f64::from(u32::try_from(shared).unwrap_or(0)) / f64::from(u32::try_from(all).unwrap_or(1))
    }
}

/// A name with plural endings and the order of its words taken out.
fn stem(name: &str) -> Vec<String> {
    let mut words: Vec<String> = name
        .split('-')
        .map(|w| w.strip_suffix('s').filter(|s| s.len() > 2).unwrap_or(w).to_owned())
        .collect();
    words.sort();
    words
}

fn distinct(a: &str, b: &str) -> bool {
    DISTINCT.iter().any(|(x, y, _)| (*x == a && *y == b) || (*x == b && *y == a))
}

pub(crate) fn check(rules: &[Audited<'_>]) -> Vec<Problem> {
    let mut out = Vec::new();
    // Alike within a pack.
    for (i, a) in rules.iter().enumerate() {
        let wa = words(&a.rule.info().summary);
        for b in &rules[i + 1..] {
            // The rows of a table share the wording of their summaries by design.
            if a.spec.key != b.spec.key || a.spec.is_table_row() || distinct(a.id(), b.id()) {
                continue;
            }
            if stem(&a.name) == stem(&b.name) {
                out.push(Problem::new(
                    b.id(),
                    "organization",
                    format!("its name is a variant of `{}`", a.id()),
                ));
            }
            let wb = words(&b.rule.info().summary);
            let alike = likeness(&wa, &wb);
            if alike >= 0.75 {
                out.push(Problem::new(
                    b.id(),
                    "organization",
                    format!(
                        "its summary is close to that of `{}` ({:.0} % shared words)",
                        a.id(),
                        alike * 100.0
                    ),
                ));
            }
        }
    }
    // One name per concept.
    for rule in rules {
        for (name, aliases) in CONCEPTS {
            if aliases.contains(&rule.name.as_str()) {
                out.push(Problem::new(
                    rule.id(),
                    "organization",
                    format!("the concept is called `{name}` in every pack"),
                ));
            }
        }
    }
    // The same concept under different names in different packs.
    for (i, a) in rules.iter().enumerate() {
        let wa = words(&a.rule.info().summary);
        for b in &rules[i + 1..] {
            if a.spec.key == b.spec.key || a.name == b.name || distinct(a.id(), b.id()) {
                continue;
            }
            let alike = likeness(&wa, &words(&b.rule.info().summary));
            if alike >= 0.8 {
                out.push(Problem::new(
                    b.id(),
                    "organization",
                    format!(
                        "it finds what `{}` finds ({:.0} % shared words) under another name",
                        a.id(),
                        alike * 100.0
                    ),
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{likeness, stem, words};

    #[test]
    fn summaries_and_names_are_compared_by_their_words() {
        let a = words("a value is assigned to itself");
        let b = words("the value is assigned to itself");
        assert!((likeness(&a, &b) - 1.0).abs() < f64::EPSILON);
        assert!(likeness(&a, &words("a file is never closed")) < 0.5);
        assert_eq!(stem("duplicate-conditions"), stem("condition-duplicate"));
        assert_ne!(stem("dead-store"), stem("dead-code"));
    }
}
