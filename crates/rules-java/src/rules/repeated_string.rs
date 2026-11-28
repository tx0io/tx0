use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{ANNOTATION, LITERAL, STRING_LITERAL, SWITCH_LABEL};
use tx0_rule::{Context, Rule};

use super::support::{info_with, limit};

/// The same string literal written many times in one file, as a key, a header name or a
/// message, has to be changed in every place at once, and a typo in one copy goes
/// unnoticed. A constant keeps it in one place.
///
/// Counted are string literals of at least six characters, outside annotations and `case`
/// labels. A literal that occurs at least the parameter `min-count` times, 3 by default, is
/// reported once, at its first occurrence.
pub(crate) struct RepeatedString(RuleInfo);

impl RepeatedString {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "repeated-string-literal",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "the same string literal is written several times in a file",
            &[("min-count", ParamValue::Integer(3), "how often a literal must occur to be reported")],
        ))
    }
}

impl Default for RepeatedString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let min = limit(cx, "min-count").max(2);
        let mut literals: Vec<_> = cx
            .nodes_of(LITERAL)
            .filter(|l| l.first_token().is_some_and(|t| t.kind() == STRING_LITERAL && t.text().len() >= 8))
            .filter(|l| !l.ancestors().any(|a| a.kind() == ANNOTATION || a.kind() == SWITCH_LABEL))
            .collect();
        literals.sort_by(|a, b| a.text().cmp(b.text()).then(a.id().cmp(&b.id())));
        let mut found = Vec::new();
        for group in literals.chunk_by(|a, b| a.text() == b.text()) {
            if group.len() >= min {
                found.push((group[0], group.len()));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (literal, count) in found {
            let text = cx.text_of(literal).trim_matches('"').to_owned();
            cx.report(literal, format!("the string `{text}` occurs {count} times in this file")).emit();
        }
    }
}
