use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{AND_KW, BINARY_EXPR, ELSIF_CLAUSE, EXCEPTION_HANDLER, IF_STMT, OR_KW, WHEN_CLAUSE};
use tx0_syntax::SyntaxNode;

use super::info_with;
use crate::flow::{LOOPS, own_nodes};
use crate::syntax::{ROUTINES, binary, routine_name};

/// The number of paths through a routine: one, plus one per `IF`, `ELSIF`, loop, `WHEN`
/// branch, exception handler, and `AND` or `OR` in a condition. Many paths need many tests.
/// The maximum is the parameter `max`, 20 by default.
pub(crate) struct CyclomaticComplexity(RuleInfo);

impl CyclomaticComplexity {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "cyclomatic-complexity",
            Tier::Strict,
            &["maintainability"],
            "a routine has more paths through it than the configured maximum",
            &[("max", 20, "the most paths a routine may have")],
        ))
    }
}

impl Default for CyclomaticComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CyclomaticComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let routines: Vec<SyntaxNode<'_>> = ROUTINES.iter().flat_map(|k| cx.nodes_of(*k)).collect();
        for routine in routines {
            let mut paths = 1usize;
            for node in own_nodes(routine) {
                let kind = node.kind();
                let branch = kind == IF_STMT
                    || kind == ELSIF_CLAUSE
                    || kind == WHEN_CLAUSE
                    || kind == EXCEPTION_HANDLER
                    || LOOPS.contains(&kind);
                let logic = kind == BINARY_EXPR
                    && binary(node).is_some_and(|b| b.op.kind() == AND_KW || b.op.kind() == OR_KW);
                if branch || logic {
                    paths += 1;
                }
            }
            if i64::try_from(paths).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let Some((name, at)) = routine_name(routine) else { continue };
            super::report(cx, at, format!("`{name}` has {paths} paths, more than {max}")).emit();
        }
    }
}
