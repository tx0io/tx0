use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Constant, arguments, callee, constant, member, recovered, unparen};

/// `parseInt(value, 1)`, `Number.parseInt(s, 40)`: the radix must be 0 or between 2 and
/// 36, and any other number makes `parseInt` return NaN for every input.
///
/// `parseInt` must be the global function or `Number.parseInt`, and the radix a number
/// literal.
pub(crate) struct ParseIntRadix(RuleInfo);

impl ParseIntRadix {
    pub(crate) fn new() -> Self {
        Self(info(
            "parse-int-radix",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`parseInt` is given a radix outside 2 to 36, so it always returns NaN",
        ))
    }
}

impl Default for ParseIntRadix {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParseIntRadix {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["parseInt"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Both ways to call it spell `parseInt`.
        if !cx.text().contains("parseInt") {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let args = arguments(call);
            let Some(Constant::Number(radix)) = args.get(1).and_then(|a| constant(unparen(*a))) else {
                continue;
            };
            if radix == 0.0 || ((2.0..=36.0).contains(&radix) && radix.fract() == 0.0) {
                continue;
            }
            let Some(target) = callee(call) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let parse_int = scopes.global(target) == Some("parseInt")
                || member(target).is_some_and(|(o, n)| n == "parseInt" && scopes.global(o) == Some("Number"));
            if !parse_int || recovered(call) {
                continue;
            }
            cx.report(call, format!("a radix of {radix} makes `parseInt` return NaN for every input")).emit();
        }
    }
}
