use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARROW_FUNCTION, CALL_EXPR};

use super::info;
use crate::syntax::{arguments, callee_name, unparen};

/// The second argument of `map`, `forEach`, `filter` and their siblings becomes `this`
/// inside the callback, but arrow functions take `this` from where they are written and
/// ignore it. The argument has no effect; the arrow already sees the outer `this`.
///
/// Reported are calls of these methods with two arguments whose first is an arrow function.
pub(crate) struct ThisArgumentIgnoredByArrow(RuleInfo);

impl ThisArgumentIgnoredByArrow {
    pub(crate) fn new() -> Self {
        Self(info(
            "this-argument-ignored-by-arrow",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an array method is given a `this` argument for an arrow function, which ignores it",
        ))
    }
}

impl Default for ThisArgumentIgnoredByArrow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThisArgumentIgnoredByArrow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("=>") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(
                callee_name(call),
                Some(
                    "map"
                        | "forEach"
                        | "filter"
                        | "some"
                        | "every"
                        | "find"
                        | "findIndex"
                        | "findLast"
                        | "findLastIndex"
                        | "flatMap"
                )
            ) {
                continue;
            }
            let args = arguments(call);
            if args.len() == 2 && unparen(args[0]).kind() == ARROW_FUNCTION {
                cx.report(args[1], "an arrow callback ignores this `this` argument").emit();
            }
        }
    }
}
