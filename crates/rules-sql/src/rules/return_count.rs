use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::RETURN_STMT;
use tx0_syntax::SyntaxNode;

use super::info_with;
use crate::flow::own_nodes;
use crate::syntax::{ROUTINES, routine_name};

/// A routine with many `RETURN` statements has many ways out, which makes it hard to see
/// what holds at its end. The maximum is the parameter `max`, 6 by default.
pub(crate) struct ReturnCount(RuleInfo);

impl ReturnCount {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "return-count",
            Tier::Strict,
            &["maintainability"],
            "a routine has more `RETURN` statements than the configured maximum",
            &[("max", 6, "the most RETURN statements a routine may have")],
        ))
    }
}

impl Default for ReturnCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let routines: Vec<SyntaxNode<'_>> = ROUTINES.iter().flat_map(|k| cx.nodes_of(*k)).collect();
        for routine in routines {
            let count = own_nodes(routine).iter().filter(|n| n.kind() == RETURN_STMT).count();
            if i64::try_from(count).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let Some((name, at)) = routine_name(routine) else { continue };
            super::report(cx, at, format!("`{name}` has {count} `RETURN` statements, more than {max}"))
                .emit();
        }
    }
}
