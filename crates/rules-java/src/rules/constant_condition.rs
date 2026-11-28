use std::collections::BTreeMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_dataflow::Value;
use tx0_ir::{Span, Terminator};
use tx0_rule::{Context, Rule};

use super::flow::{Flow, condition_at, is_literal, reads_local, reads_value};
use super::info;
use crate::scope::Scopes;

/// ```java
/// int attempts = 0;
/// ...
/// if (attempts > MAX) { // attempts is still 0 here on every path
/// ```
///
/// A condition that comes out the same on every path makes one of its branches dead code,
/// and usually means that an update of a variable was lost or the wrong variable is
/// tested.
///
/// The rule folds the constants that local variables hold through the shared IR, path by
/// path, taking a branch whose condition is known as the only way on. Reported is a
/// condition of an `if`, a loop, a conditional expression or a `when` guard, or an operand
/// of `&&`, `||` or `!` in one, that reads a local variable or parameter and has the same
/// value wherever it is reached. Conditions made of literals and constants alone, as
/// `while (true)` or `if (DEBUG)`, are meant and left alone, and so are those that read
/// only local variables set once to a literal, which serve the same purpose. A `finally`
/// block is reported only when the condition is the same in every copy the lowering makes
/// of it. Assertions are not conditions here: `assert false` marks code thought
/// unreachable, which runs on when assertions are off.
pub(crate) struct ConstantCondition(RuleInfo);

impl ConstantCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-condition",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a condition that reads local variables has the same value on every path that reaches it",
        ))
    }
}

impl Default for ConstantCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let tree = cx.tree();
        // For each condition: the value it has in every reachable copy, if it is one.
        let mut conditions: BTreeMap<Span, Option<bool>> = BTreeMap::new();
        for (body, facts) in flow.bodies() {
            if !body.blocks.iter().any(|b| matches!(b.term, Terminator::Branch { .. })) {
                continue;
            }
            let constants = facts.constants(body);
            if !constants.is_complete() {
                continue;
            }
            for id in body.block_ids() {
                let block = body.block(id);
                let Terminator::Branch { cond, .. } = &block.term else { continue };
                if !constants.is_reachable(id) {
                    continue;
                }
                let value = match constants.value(*cond) {
                    Value::Bool(b) => Some(*b),
                    _ => None,
                };
                conditions
                    .entry(block.term_span)
                    .and_modify(|known| {
                        if *known != value {
                            *known = None;
                        }
                    })
                    .or_insert(value);
            }
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (span, value) in conditions {
            let Some(value) = value else { continue };
            let Some(node) = condition_at(tree, span) else { continue };
            if !reads_local(&scopes, node) || named_constants_only(&scopes, node) {
                continue;
            }
            found.push((node, value));
        }
        for (node, value) in found {
            let text = crate::syntax::one_line(cx, node);
            cx.report(node, format!("`{text}` is always {value} here"))
                .note("the values assigned before it decide it on every path")
                .emit();
        }
    }
}

/// Whether every local variable a condition reads is set once to a literal and never
/// assigned again, as `boolean trace = false;`: a switch left in the code on purpose, like
/// a constant field.
fn named_constants_only(scopes: &Scopes<'_>, condition: tx0_syntax::SyntaxNode<'_>) -> bool {
    std::iter::once(condition)
        .chain(condition.descendants())
        .filter(|n| n.kind() == tx0_java::kind::NAME_REF)
        .filter_map(|n| super::facts::local_var(scopes, n))
        .all(|var| {
            var.node.kind() == tx0_java::kind::DECLARATOR
                && var.node.children().last().is_some_and(is_literal)
                && scopes.references(var).all(reads_value)
        })
}
