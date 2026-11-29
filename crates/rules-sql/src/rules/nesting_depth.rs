use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CASE_STMT, IF_STMT, TRY_STMT};
use tx0_syntax::SyntaxNode;

use super::info_with;
use crate::flow::LOOPS;
use crate::syntax::ROUTINES;

/// Control statements nested deeply are hard to follow. `IF`, loops, `CASE` statements and
/// `TRY` blocks count; a routine starts again at zero. The maximum is the parameter
/// `max`, 5 by default, and the statement that goes past it is reported.
pub(crate) struct NestingDepth(RuleInfo);

impl NestingDepth {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "nesting-depth",
            Tier::Strict,
            &["maintainability"],
            "control statements are nested deeper than the configured maximum",
            &[("max", 5, "the deepest nesting of control statements allowed")],
        ))
    }
}

impl Default for NestingDepth {
    fn default() -> Self {
        Self::new()
    }
}

fn is_control(node: SyntaxNode<'_>) -> bool {
    let kind = node.kind();
    kind == IF_STMT || kind == CASE_STMT || kind == TRY_STMT || LOOPS.contains(&kind)
}

impl Rule for NestingDepth {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let controls: Vec<SyntaxNode<'_>> =
            [IF_STMT, CASE_STMT, TRY_STMT].into_iter().chain(LOOPS).flat_map(|k| cx.nodes_of(k)).collect();
        for node in controls {
            let depth = std::iter::once(node)
                .chain(node.ancestors().take_while(|a| !ROUTINES.contains(&a.kind())))
                .filter(|n| is_control(*n))
                .count();
            let parent_depth = depth.saturating_sub(1);
            if i64::try_from(depth).unwrap_or(i64::MAX) > max
                && i64::try_from(parent_depth).unwrap_or(i64::MAX) == max
            {
                super::report(cx, node, format!("control statements are nested more than {max} deep here"))
                    .emit();
            }
        }
    }
}
