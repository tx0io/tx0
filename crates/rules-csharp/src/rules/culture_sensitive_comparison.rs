use crate::syntax::{calls_named, string_value};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `string.Compare(a, b)`, `a.CompareTo(b)`, and `StartsWith`, `EndsWith` and `IndexOf` with
/// a string argument use the culture of the current thread: results change between machines,
/// and in some cultures letters compare in surprising ways. Identifiers, keys, paths and
/// protocol text want `StringComparison.Ordinal`. The rule reports these calls with a string
/// literal of more than one character and no comparison argument.
pub(crate) struct CultureSensitiveComparison(RuleInfo);

impl CultureSensitiveComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "culture-sensitive-comparison",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "strings are compared or searched with the current culture's rules, though no `StringComparison` is given",
        ))
    }
}

impl Default for CultureSensitiveComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CultureSensitiveComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["StartsWith", "EndsWith", "IndexOf", "LastIndexOf", "Compare"]) {
            let args: Vec<_> = call.arguments().collect();
            if call.args.text().windows(10).any(|w| w == b"Comparison" || w == b"ultureInfo") {
                continue;
            }
            let literal_long =
                |n: tx0_syntax::SyntaxNode<'_>| string_value(n).is_some_and(|s| s.chars().count() > 1);
            let flagged = if call.named("Compare") {
                call.receiver_is(&["string", "String"]) && args.len() == 2
            } else {
                call.receiver.is_some() && args.len() == 1 && literal_long(args[0])
            };
            if flagged {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(call.node, format!("`{name}` compares by the current culture"))
                    .note("pass a `StringComparison`")
                    .emit();
            }
        }
    }
}
