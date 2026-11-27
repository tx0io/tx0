use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::sites;
use crate::scope::Scopes;

/// `line.split("(")`, `Pattern.compile("[a-z")` and `text.replaceAll("{name}", value)`
/// throw a `PatternSyntaxException` the first time they run: the pattern is not valid in the
/// syntax of `java.util.regex.Pattern`. Common causes are unescaped parentheses, brackets
/// and braces, quantifiers with nothing to repeat, ranges that run backwards and escapes
/// that `Pattern` does not define.
///
/// Reported is a pattern written as a string literal, or a concatenation of literals, given
/// to `Pattern.compile`, `Pattern.matches`, or `matches`, `split`, `replaceAll` or
/// `replaceFirst` of a `String`, that `Pattern.compile` would reject.
pub(crate) struct InvalidRegex(RuleInfo);

impl InvalidRegex {
    pub(crate) fn new() -> Self {
        Self(info(
            "invalid-regex",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a pattern string is malformed, so Pattern.compile throws",
        ))
    }
}

impl Default for InvalidRegex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InvalidRegex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            if let Err(problem) = site.parsed {
                found.push((site.node, problem.0));
            }
        }
        for (node, problem) in found {
            cx.report(node, format!("this regular expression does not compile: {problem}")).emit();
        }
    }
}
