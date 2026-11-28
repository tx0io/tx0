use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, BREAK_STMT, CONTINUE_STMT, MODULE, RAISE_STMT, RETURN_STMT, YIELD_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxKind, SyntaxNode};

use super::info;
use crate::syntax::in_nested_scope;

/// Statements after `return`, `raise`, `break` or `continue` in the same block never run.
///
/// A `yield` after a `return`, as in `return` followed by `yield`, is the way to write a
/// generator that yields nothing: it never runs, but it makes the function a generator,
/// so it is not reported. Blocks the parser could not read completely are skipped.
pub(crate) struct UnreachableCode(RuleInfo);

impl UnreachableCode {
    pub(crate) fn new() -> Self {
        Self(info("unreachable-code", Tier::Default, Level::Warning, &["bug"], "code that can never run"))
    }
}

impl Default for UnreachableCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnreachableCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut blocks: Vec<SyntaxNode<'_>> = cx.nodes_of(MODULE).chain(cx.nodes_of(BLOCK)).collect();
        blocks.sort_unstable_by_key(|n| n.id().0);
        for block in blocks {
            if block.children().any(|s| s.kind() == SyntaxKind::ERROR) {
                continue;
            }
            let mut statements = block.children();
            let mut previous = statements.next();
            for next in statements {
                let Some(last) = previous.replace(next) else { break };
                if [RETURN_STMT, RAISE_STMT, BREAK_STMT, CONTINUE_STMT].contains(&last.kind()) {
                    if !makes_generator(next) {
                        cx.report(next, "this code is never reached")
                            .label(last, "control leaves here")
                            .emit();
                    }
                    break;
                }
            }
        }
    }
}

/// Whether a statement contains a `yield` of the function it is in.
fn makes_generator(stmt: SyntaxNode<'_>) -> bool {
    stmt.descendants().any(|n| n.kind() == YIELD_EXPR && !in_nested_scope(n, stmt))
}
