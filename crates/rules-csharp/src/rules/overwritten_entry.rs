use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, BLOCK, BRACKETED_ARG_LIST, ELEMENT_ACCESS, EXPR_STMT, TRY_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{BODIES, in_test_code, may_vary, operation, same_tokens, unparen};

/// `map[key] = a;` followed by `map[key] = b;` replaces the first value before anything can
/// read it: the first statement does nothing but evaluate its value. Usually one of the keys
/// was meant to be another, after copying the line. The rule looks at statements next to each
/// other in one block, both plain assignments to an element with the same receiver and the
/// same key, written without calls or increments, where the second value does not read the
/// receiver. The protected block of a `try` is left alone, as there the first value may be
/// what a handler sees, and so is test code, which sets an entry twice to test the setter.
pub(crate) struct OverwrittenEntry(RuleInfo);

impl OverwrittenEntry {
    pub(crate) fn new() -> Self {
        Self(info(
            "overwritten-entry",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an element of a collection is assigned twice in a row with the same key, so the first value is lost",
        ))
    }
}

impl Default for OverwrittenEntry {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverwrittenEntry {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for block in cx.nodes_of(BLOCK) {
            if in_try(block) {
                continue;
            }
            let mut previous: Option<(SyntaxNode<'_>, SyntaxNode<'_>)> = None;
            for stmt in block.children() {
                let current = element_assignment(stmt);
                if let (Some((first, target)), Some((second, again))) = (previous, current)
                    && same_tokens(target, again)
                    && !reads(second, target)
                    && !in_test_code(cx, block)
                {
                    let shown = cx.one_line(target);
                    cx.report(
                        first,
                        format!("`{shown}` is assigned again on the next statement before it is read"),
                    )
                    .label(second, "replaced here")
                    .emit();
                }
                previous = current;
            }
        }
    }
}

/// The assignment `receiver[key] = value` a statement consists of, and its target, when
/// receiver and key have no effects.
fn element_assignment(stmt: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, SyntaxNode<'_>)> {
    if stmt.kind() != EXPR_STMT {
        return None;
    }
    let expr = unparen(stmt.first_child()?);
    if expr.kind() != ASSIGN_EXPR {
        return None;
    }
    let op = operation(expr).filter(|op| op.operator == "=")?;
    let target = unparen(op.left);
    if target.kind() != ELEMENT_ACCESS || target.child(BRACKETED_ARG_LIST).is_none() || may_vary(target) {
        return None;
    }
    Some((expr, target))
}

/// Whether the value of the second assignment reads the receiver of the target.
fn reads(assignment: SyntaxNode<'_>, target: SyntaxNode<'_>) -> bool {
    let Some(receiver) = target.first_child() else { return true };
    let Some(op) = operation(assignment) else { return true };
    op.right.descendants().any(|n| n.kind() == receiver.kind() && same_tokens(n, receiver))
}

/// Whether a block is in the protected part of a `try`, within the same body.
fn in_try(block: SyntaxNode<'_>) -> bool {
    let mut child = block;
    for ancestor in block.ancestors().take_while(|a| !BODIES.contains(&a.kind())) {
        if ancestor.kind() == TRY_STMT && child.kind() == BLOCK {
            return true;
        }
        child = ancestor;
    }
    false
}
