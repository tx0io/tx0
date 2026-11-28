use crate::syntax::{calls_named, may_vary, one_line, same_tokens};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Math.Max(a, a)` is `a`, `string.Equals(x, x)` is true and `s.Replace(old, old)` changes
/// nothing: the second argument was meant to be something else. The rule reports
/// `Math.Min`, `Math.Max`, `ReferenceEquals`, `Compare` and `CompareOrdinal` with two
/// identical arguments that have no side effects, and `Replace` with the same literal twice.
/// `Equals(x, x)` is left alone: on vectors and floating-point values it is the usual test
/// for `NaN`.
pub(crate) struct SameArgumentTwice(RuleInfo);

impl SameArgumentTwice {
    pub(crate) fn new() -> Self {
        Self(info(
            "same-argument-twice",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a method that compares or combines two values is given the same expression twice",
        ))
    }
}

impl Default for SameArgumentTwice {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SameArgumentTwice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Min", "Max", "Equals", "Compare", "Replace"]) {
            return;
        }
        for call in
            calls_named(cx, &["Min", "Max", "ReferenceEquals", "Compare", "CompareOrdinal", "Replace"])
        {
            let args: Vec<_> = call.arguments().collect();
            if args.len() != 2 || !same_tokens(args[0], args[1]) || may_vary(args[0]) {
                continue;
            }
            if call.named("Replace") && args[0].kind() != tx0_csharp::kind::LITERAL {
                continue;
            }
            if (call.named("Min") || call.named("Max"))
                && !call.receiver_is(&["Math", "MathF", "System.Math"])
            {
                continue;
            }
            let shown = one_line(cx, args[0]);
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(call.node, format!("`{name}` is given `{shown}` twice")).emit();
        }
    }
}
