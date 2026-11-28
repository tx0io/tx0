use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{calls_named, string_value};
use crate::scope::Scopes;
use crate::types::{STRING, type_of};

/// `text.replaceAll("-", "_")` compiles a regular expression on every call to replace a
/// plain string. When the pattern has no character with a meaning in regular expressions
/// and the replacement has no `$` or `\`, `replace` does the same without the regex. The
/// fix calls `replace`.
pub(crate) struct RegexReplaceLiteral(RuleInfo);

impl RegexReplaceLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-replace-literal",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "`replaceAll` is given a pattern with no regular expression syntax",
        ))
    }
}

impl Default for RegexReplaceLiteral {
    fn default() -> Self {
        Self::new()
    }
}

const META: &str = r"\^$.|?*+()[]{}";

impl Rule for RegexReplaceLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["replaceAll"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["replaceAll"]) {
            let Some(receiver) = call.receiver else { continue };
            let mut args = call.arguments();
            let (Some(pattern), Some(replacement), None) = (args.next(), args.next(), args.next()) else {
                continue;
            };
            let (Some(p), Some(r)) = (string_value(pattern), string_value(replacement)) else { continue };
            let plain = !p.is_empty() && !p.chars().any(|c| META.contains(c)) && !r.contains(['$', '\\']);
            if plain && type_of(&scopes, receiver) == Some(STRING) {
                found.push((node, call.name));
            }
        }
        for (node, name) in found {
            let range = name.text_range();
            let edit = tx0_diagnostics::Edit {
                span: tx0_diagnostics::Span::new(range.start, range.end),
                replacement: "replace".to_owned(),
            };
            cx.report(node, "`replaceAll` with a plain pattern can be `replace`")
                .fix(Applicability::Safe, "call `replace`", vec![edit])
                .emit();
        }
    }
}
