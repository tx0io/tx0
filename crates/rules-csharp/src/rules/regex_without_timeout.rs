use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARG_LIST, OBJECT_CREATION};
use tx0_rule::{Context, Rule};

use crate::syntax::{calls_named, is_string_literal, unparen};
use crate::types::{type_child, type_text};

use super::info;

/// The .NET regular expression engine backtracks, and some patterns take exponential time on
/// crafted input. When the pattern itself comes from a variable, nobody has checked it for
/// such cases; a match timeout, or `RegexOptions.NonBacktracking`, bounds the cost. Literal
/// patterns are left alone.
pub(crate) struct RegexWithoutTimeout(RuleInfo);

impl RegexWithoutTimeout {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-without-timeout",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-1333"],
            "a regular expression built from a variable pattern runs without a timeout",
        ))
    }
}

impl Default for RegexWithoutTimeout {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexWithoutTimeout {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Regex"]) {
            return;
        }
        for new in cx.nodes_of(OBJECT_CREATION) {
            if !type_child(new).map(type_text).is_some_and(|t| t == "Regex" || t.ends_with(".Regex")) {
                continue;
            }
            let Some(args) = new.child(ARG_LIST) else { continue };
            let values: Vec<_> = args.children().filter_map(tx0_syntax::SyntaxNode::first_child).collect();
            let Some(pattern) = values.first().copied().map(unparen) else { continue };
            let bounded =
                args.text().windows(8).any(|w| w == b"TimeSpan" || w == b"NonBackt") || values.len() >= 3;
            if !bounded
                && !is_string_literal(pattern)
                && pattern.kind() != tx0_csharp::kind::INTERPOLATED_STRING
            {
                cx.report(new, "a regular expression with a variable pattern has no timeout").emit();
            }
        }
        for call in calls_named(cx, &["IsMatch", "Match", "Matches", "Replace", "Split"]) {
            if !call.receiver_is(&["Regex", "System.Text.RegularExpressions.Regex"]) {
                continue;
            }
            let values: Vec<_> = call.arguments().collect();
            let Some(pattern) = values.get(1).copied().map(unparen) else { continue };
            let bounded = call.args.text().windows(8).any(|w| w == b"TimeSpan" || w == b"NonBackt");
            if !bounded && !is_string_literal(pattern) {
                cx.report(call.node, "a regular expression with a variable pattern has no timeout").emit();
            }
        }
    }
}
