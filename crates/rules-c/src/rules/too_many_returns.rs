use tx0_c::kind::{FUNCTION_DEF, RETURN_STMT};
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{defined_name, info_with};

/// Many exits make it hard to see what a function leaves behind on each path and to add
/// cleanup at the end. Returns in nested functions count for those. The maximum is the
/// parameter `max`, 6 by default.
pub(crate) struct TooManyReturns(RuleInfo);

impl TooManyReturns {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "too-many-returns",
            Tier::All,
            &["maintainability"],
            "a function has more `return` statements than the configured maximum",
            &[("max", 6, "the most return statements a function may have")],
        ))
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for def in cx.nodes_of(FUNCTION_DEF) {
            let nested = def.descendants().skip(1).any(|n| n.kind() == FUNCTION_DEF);
            let count = def
                .descendants()
                .filter(|n| {
                    n.kind() == RETURN_STMT && (!nested || crate::facts::function_of(*n) == Some(def))
                })
                .count();
            if i64::try_from(count).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let Some((name, at)) = defined_name(def) else { continue };
            cx.report(at, format!("`{name}` has {count} return statements, more than {max}")).emit();
        }
    }
}
