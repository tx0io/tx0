use std::collections::BTreeMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_ir::{BlockId, Constant, Dominators, Inst, OpKind, Span, Terminator, ValueId};
use tx0_java::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule};

use super::flow::{Flow, condition_at, node_at, null_pointer_caught};
use super::info;
use super::null_flow::dereferenced;

/// ```java
/// String name = user.getName();
/// if (user == null) { // too late: the line above already threw
///     return ANONYMOUS;
/// }
/// ```
///
/// A comparison with `null` after the variable was dereferenced on every path to it can
/// never find `null`: had it been `null`, the dereference would have thrown first. Either
/// the check belongs before the first use, or it is dead code.
///
/// Reported is a comparison of a local variable with `null`, in the condition of an `if`,
/// a loop or a conditional expression, where the IR shows a method call, field access or
/// element assignment through the same value on every path to it, with no assignment in
/// between. Method calls inside the block of a `try` with a handler do not count, and
/// neither do dereferences in a `try` block that catches `NullPointerException` or a
/// supertype, nor those in an `assert`, which runs only when assertions are on.
pub(crate) struct NullCheckAfterDereference(RuleInfo);

impl NullCheckAfterDereference {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-check-after-dereference",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-476"],
            "a variable is compared with null after every path to the check has dereferenced it",
        ))
    }
}

impl Default for NullCheckAfterDereference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullCheckAfterDereference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let tree = cx.tree();
        // For each null check: whether every copy comes after a dereference, and where.
        let mut checks: BTreeMap<Span, Option<Span>> = BTreeMap::new();
        for (body, _) in flow.bodies() {
            let null_checks: Vec<(BlockId, Span, ValueId)> = body
                .block_ids()
                .filter_map(|id| {
                    let block = body.block(id);
                    let Terminator::Branch { cond, .. } = &block.term else { return None };
                    let Some(Inst::Op { op: OpKind::Eq | OpKind::Ne, args, .. }) = body.def_inst(*cond)
                    else {
                        return None;
                    };
                    let null = |v: &ValueId| body.constant(*v) == Some(&Constant::Null);
                    // A copy that compares `null` with itself has dereferenced nothing.
                    let checked = match args.as_slice() {
                        [a, b] if null(b) => *a,
                        [a, b] if null(a) => *b,
                        _ => return None,
                    };
                    Some((id, block.term_span, checked))
                })
                .collect();
            if null_checks.is_empty() {
                continue;
            }
            let mut derefs: Vec<(ValueId, BlockId, Span)> = Vec::new();
            for id in body.block_ids() {
                let block = body.block(id);
                for (i, inst) in block.insts.iter().enumerate() {
                    if let Some(base) = dereferenced(inst) {
                        derefs.push((base, id, block.spans[i]));
                    }
                }
            }
            if derefs.is_empty() {
                continue;
            }
            let dominators = Dominators::new(body);
            for (block, span, value) in null_checks {
                let before = derefs
                    .iter()
                    .filter(|(base, at, _)| *base == value && dominators.dominates(*at, block))
                    .find(|(_, _, s)| {
                        node_at(tree, *s).is_some_and(|n| !null_pointer_caught(n) && !in_assert(n))
                    })
                    .map(|(_, _, s)| *s);
                checks
                    .entry(span)
                    .and_modify(|known| {
                        if before.is_none() {
                            *known = None;
                        }
                    })
                    .or_insert(before);
            }
        }
        let mut found = Vec::new();
        for (span, deref) in checks {
            let Some(deref) = deref else { continue };
            let Some(node) = condition_at(tree, span).filter(|n| n.kind() == BINARY_EXPR && !in_assert(*n))
            else {
                continue;
            };
            let Some(used) = node_at(tree, deref) else { continue };
            found.push((node, used));
        }
        for (node, used) in found {
            let text = crate::syntax::one_line(cx, node);
            cx.report(node, format!("`{text}` comes after the value was already dereferenced"))
                .label(used, "dereferenced here, which throws if it is null")
                .note("if it can be null, the check belongs before the first use; if not, the check is dead")
                .emit();
        }
    }
}

/// Whether a node is part of an `assert` statement, which runs only when assertions are on.
fn in_assert(node: tx0_syntax::SyntaxNode<'_>) -> bool {
    crate::syntax::enclosing(node).any(|a| a.kind() == tx0_java::kind::ASSERT_STMT)
}
