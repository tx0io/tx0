use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::sites;
use crate::scope::Scopes;

/// `Pattern.compile` parses a pattern, and `String.matches`, `replaceAll` and `split` with
/// more than a plain character do too, on every call. A constant pattern compiled once
/// into a `static final Pattern` costs nothing per pass.
///
/// Reported is such a call with a constant pattern inside a loop.
pub(crate) struct RegexCompiledInLoop(RuleInfo);

impl RegexCompiledInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-compiled-in-loop",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a constant regular expression is compiled inside a loop, so the same pattern is parsed on every pass",
        ))
    }
}

impl Default for RegexCompiledInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexCompiledInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            // `split` takes a fast path, without compiling, for one character or an escaped
            // character that is not a letter or digit.
            let chars: Vec<char> = site.source.chars().collect();
            let trivial = site.method == "split"
                && (chars.len() == 1
                    || (chars.len() == 2 && chars[0] == '\\' && !chars[1].is_ascii_alphanumeric()));
            // The collection a `for` loop walks is evaluated once, before the loop.
            let in_body = crate::syntax::enclosing(site.node).any(|a| {
                crate::syntax::LOOPS.contains(&a.kind())
                    && !(a.kind() == tx0_java::kind::FOREACH_STMT
                        && a.children()
                            .nth(1)
                            .is_some_and(|i| i.text_range().contains(site.node.text_range().start)))
            });
            if !trivial && in_body {
                found.push(site.node);
            }
        }
        for node in found {
            cx.report(node, "this pattern is compiled again on every pass of the loop").emit();
        }
    }
}
