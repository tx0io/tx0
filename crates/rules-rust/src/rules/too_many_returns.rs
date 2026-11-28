use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_rust::kind::*;

use super::info;
use crate::syntax::item_name;

/// A function with many exits makes it hard to see what holds at its end. Returns inside
/// closures and nested functions do not count. The maximum is the parameter
/// `max_returns`, 8 by default.
pub(crate) struct TooManyReturns(RuleInfo);

impl TooManyReturns {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "too-many-returns",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a function has more `return` expressions than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_returns".to_owned(),
            default: ParamValue::Integer(8),
            description: "the most `return` expressions a function may have".to_owned(),
        }];
        Self(info)
    }
}

impl Default for TooManyReturns {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TooManyReturns {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_returns")).unwrap_or(usize::MAX);
        for function in cx.nodes_of(FN) {
            let count = function
                .descendants()
                .filter(|d| d.kind() == RETURN_EXPR)
                .filter(|d| {
                    !d.ancestors()
                        .take_while(|a| *a != function)
                        .any(|a| a.kind() == FN || a.kind() == CLOSURE_EXPR)
                })
                .count();
            if count > max {
                let name = item_name(function).unwrap_or("this function").to_owned();
                cx.report(
                    function.child(NAME).unwrap_or(function),
                    format!("`{name}` has {count} `return` expressions, more than {max}"),
                )
                .emit();
            }
        }
    }
}
