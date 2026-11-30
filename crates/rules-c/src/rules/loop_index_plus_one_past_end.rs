use tx0_c::kind::{BINARY_EXPR, EQ2, FOR_STMT, GT, GT_EQ, INDEX_EXPR, LITERAL, LT, LT_EQ, NEQ, PLUS, SLASH};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::parts::{Direction, for_parts, stepped, text};
use super::sizeof_pointer_length::sizeof_operand;
use super::{as_written, info};
use crate::facts::{array_length, char_array, constant, refers_to};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{operation, unparen};

/// `for (i = 0; i < 8; i++) out[i] = in[i + 1];` with `in` declared with 8 elements: on the
/// last step `i + 1` is 8, and the loop reads one past the end of `in`. The loop should
/// stop one step earlier, at `i < 8 - 1`.
///
/// The condition must compare the counter, which the loop counts up by one, by `<` with the
/// length of an array the file declares, not a parameter: its literal length,
/// `sizeof a / sizeof a[0]`, or `sizeof a` for an array of characters. The body must index
/// that array with the counter plus one and test the counter in no comparison of its own.
pub(crate) struct LoopIndexPlusOnePastEnd(RuleInfo);

impl LoopIndexPlusOnePastEnd {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-index-plus-one-past-end",
            Tier::Strict,
            Level::Warning,
            &["bug", "security", "cwe-193"],
            "a loop over the whole of an array indexes it with the counter plus one, which is past the end on the last step",
        ))
    }
}

impl Default for LoopIndexPlusOnePastEnd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopIndexPlusOnePastEnd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let loops: Vec<_> = cx.nodes_of(FOR_STMT).collect();
        for stmt in loops {
            let Some(parts) = for_parts(stmt) else { continue };
            let (Some(condition), Some(step), Some(body)) = (parts.condition, parts.step, parts.body) else {
                continue;
            };
            let Some((counter, Direction::Up)) = stepped(&scopes, step) else { continue };
            if !steps_by_one(step) {
                continue;
            }
            let condition = unparen(condition);
            let Some(op) = operation(condition).filter(|_| condition.kind() == BINARY_EXPR) else { continue };
            let bound = match op.op() {
                k if k == LT && refers_to(&scopes, unparen(op.left), counter) => op.right,
                k if k == GT && refers_to(&scopes, unparen(op.right), counter) => op.left,
                _ => continue,
            };
            let Some((indexed, array)) = body.descendants().find_map(|n| {
                if n.kind() != INDEX_EXPR
                    || !n.children().nth(1).is_some_and(|i| plus_one(&scopes, i, counter))
                {
                    return None;
                }
                let array = scopes.decl_of(n.first_child()?)?;
                is_length(&scopes, bound, array).then_some((n, array))
            }) else {
                continue;
            };
            if compares_counter(&scopes, body, counter) || !as_written(&scopes, stmt) {
                continue;
            }
            let (name, i) = (text(array.name), text(counter.name));
            cx.report(
                indexed,
                format!("`{name}[{i} + 1]` is one past the end of `{name}` on the last step of the loop"),
            )
            .label(bound, format!("the loop runs `{i}` up to the last index of `{name}`"))
            .note("stop the loop one step earlier, or test the index first")
            .emit();
        }
    }
}

/// Whether a bound is the length of an array the file declares, not a parameter: its
/// literal length, `sizeof a / sizeof a[0]` or `sizeof a / sizeof *a`, or `sizeof a` for an
/// array of characters.
fn is_length(scopes: &Scopes<'_>, bound: SyntaxNode<'_>, array: Decl<'_>) -> bool {
    if !array.is_object() || array.kind == DeclKind::Parameter {
        return false;
    }
    let Some(length) = array_length(&array) else { return false };
    let bound = unparen(bound);
    if bound.kind() == LITERAL {
        return constant(bound) == Some(i128::from(length));
    }
    if let Some(operand) = sizeof_operand(bound) {
        return scopes.decl_of(operand) == Some(array) && char_array(&array);
    }
    let Some(op) = operation(bound).filter(|o| bound.kind() == BINARY_EXPR && o.op() == SLASH) else {
        return false;
    };
    let whole = sizeof_operand(op.left).is_some_and(|o| scopes.decl_of(o) == Some(array));
    let element = sizeof_operand(op.right).map(unparen).is_some_and(|e| {
        (e.kind() == INDEX_EXPR || e.kind() == tx0_c::kind::PREFIX_EXPR)
            && e.first_child().is_some_and(|b| refers_to(scopes, unparen(b), array))
    });
    whole && element
}

/// Whether an index is the counter plus one: `i + 1` or `1 + i`.
fn plus_one(scopes: &Scopes<'_>, index: SyntaxNode<'_>, counter: Decl<'_>) -> bool {
    let index = unparen(index);
    let Some(op) = operation(index).filter(|o| index.kind() == BINARY_EXPR && o.op() == PLUS) else {
        return false;
    };
    let one = |n: SyntaxNode<'_>| unparen(n).kind() == LITERAL && constant(n) == Some(1);
    (refers_to(scopes, unparen(op.left), counter) && one(op.right))
        || (one(op.left) && refers_to(scopes, unparen(op.right), counter))
}

/// Whether the body compares the counter, or the counter plus or minus something, as a
/// test that the next index is in bounds does.
fn compares_counter(scopes: &Scopes<'_>, body: SyntaxNode<'_>, counter: Decl<'_>) -> bool {
    body.descendants().any(|n| {
        n.kind() == BINARY_EXPR
            && operation(n).is_some_and(|o| {
                let op = o.op();
                (op == LT || op == LT_EQ || op == GT || op == GT_EQ || op == EQ2 || op == NEQ)
                    && (counted(scopes, o.left, counter) || counted(scopes, o.right, counter))
            })
    })
}

/// Whether an operand is the counter, or a sum or difference with it.
fn counted(scopes: &Scopes<'_>, operand: SyntaxNode<'_>, counter: Decl<'_>) -> bool {
    let operand = unparen(operand);
    if refers_to(scopes, operand, counter) || mentions_by_macro(operand, counter) {
        return true;
    }
    operand.kind() == BINARY_EXPR
        && operation(operand).is_some_and(|o| {
            (o.op() == PLUS || o.op() == tx0_c::kind::MINUS)
                && (refers_to(scopes, unparen(o.left), counter)
                    || refers_to(scopes, unparen(o.right), counter))
        })
}

/// Whether a macro use spells the counter, which it may compare.
fn mentions_by_macro(operand: SyntaxNode<'_>, counter: Decl<'_>) -> bool {
    operand.kind() == tx0_c::kind::CALL_EXPR
        && operand
            .child(tx0_c::kind::ARG_LIST)
            .is_some_and(|a| a.tokens().any(|t| t.text() == counter.name.text()))
}

/// Whether a step adds one: `i++`, `++i` or `i += 1`.
fn steps_by_one(step: SyntaxNode<'_>) -> bool {
    let step = unparen(step);
    if step.kind() == tx0_c::kind::ASSIGN_EXPR {
        return operation(step)
            .is_some_and(|o| o.op() == tx0_c::kind::PLUS_EQ && constant(o.right) == Some(1));
    }
    step.child_tokens().any(|t| t.kind() == tx0_c::kind::PLUS2)
}
