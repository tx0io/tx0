use tx0_config::{RuleInfo, Tier};
use tx0_php::kind::RETURN_STMT;
use tx0_rule::{Context, Rule};

use super::info_with;
use super::metrics::{functions, own_nodes};

/// A function with many `return` statements has many exits to keep in mind when reading
/// or changing it. The maximum is the parameter `max`, 5 by default.
pub(crate) struct ReturnCount(RuleInfo);

impl ReturnCount {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "return-count",
            Tier::Strict,
            &["maintainability"],
            "a function has more return statements than the configured maximum",
            &[("max", 5, "the most return statements a function may have")],
        ))
    }
}

impl Rule for ReturnCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let mut found = Vec::new();
        for (function, name, at) in functions(cx) {
            let returns = own_nodes(function).into_iter().filter(|n| n.kind() == RETURN_STMT).count();
            if i64::try_from(returns).unwrap_or(i64::MAX) > max {
                found.push((at, name, returns));
            }
        }
        for (at, name, returns) in found {
            cx.report(at, format!("{name} has {returns} return statements, more than {max}"))
                .note("split it, or collect the result and return it once")
                .emit();
        }
    }
}
