use tx0_c::kind::{DECLARATION, FUNCTION_DEF, INIT_DECLARATOR};
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{defined_name, info_with};

/// A function with many local variables keeps a lot of state in mind at once, and usually
/// does several things that could be functions of their own. Variables declared anywhere in
/// the body count, also in nested blocks and the heads of `for` loops, but not those of
/// functions nested in it. The maximum is the parameter `max`, 20 by default.
pub(crate) struct LocalVariableCount(RuleInfo);

impl LocalVariableCount {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "local-variable-count",
            Tier::Strict,
            &["maintainability"],
            "a function declares more local variables than the configured maximum",
            &[("max", 20, "the most local variables a function may declare")],
        ))
    }
}

impl Default for LocalVariableCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LocalVariableCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(body) = def.children().last() else { continue };
            let count = body
                .descendants()
                .filter(|n| n.kind() == INIT_DECLARATOR)
                .filter(|n| n.parent().is_some_and(|d| d.kind() == DECLARATION))
                .filter(|n| n.ancestors().find(|a| a.kind() == FUNCTION_DEF) == Some(def))
                .count();
            if i64::try_from(count).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let Some((name, at)) = defined_name(def) else { continue };
            cx.report(at, format!("`{name}` declares {count} local variables, more than {max}"))
                .note("move parts of the function, with their variables, into functions of their own")
                .emit();
        }
    }
}
