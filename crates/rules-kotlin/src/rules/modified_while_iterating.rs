use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// `for (item in items) { if (item.done) items.remove(item) }` changes `items` under its own
/// iterator: the next step throws `ConcurrentModificationException`, or skips elements.
/// `removeAll`, `removeIf` or an explicit iterator with `iterator.remove()` do it safely.
///
/// Reported for `add`, `remove`, `removeAt`, `addAll`, `removeAll`, `clear` and `put` on the
/// variable iterated by a `for` loop or by `forEach`, unless the loop is left right after the
/// change with `break` or `return`.
pub(crate) struct ModifiedWhileIterating(RuleInfo);

impl ModifiedWhileIterating {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutation-during-iteration",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a collection is changed while a loop iterates over it, which throws `ConcurrentModificationException`",
        ))
    }
}

impl Default for ModifiedWhileIterating {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ModifiedWhileIterating {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !MUTATORS.contains(&name) {
                continue;
            }
            let Some(receiver) = call.receiver().map(unparen) else { continue };
            if receiver.kind() != NAME_REF || scopes.var_of(receiver).is_none() {
                continue;
            }
            let Some(iterated) = iterated_by_enclosing_loop(node, receiver, &scopes) else { continue };
            if leaves_after(node) {
                continue;
            }
            cx.report(node, format!("`{}` is changed while it is being iterated", text(receiver)))
                .label(iterated, "iterated here")
                .note("use `removeAll`, `removeIf`, or an iterator's `remove`")
                .emit();
        }
    }
}

const MUTATORS: &[&str] = &["add", "remove", "removeAt", "addAll", "removeAll", "clear", "put"];

/// The expression of the innermost `for` or `forEach` around `node` that iterates the same
/// variable as `receiver`.
fn iterated_by_enclosing_loop<'a>(
    node: SyntaxNode<'a>,
    receiver: SyntaxNode<'_>,
    scopes: &Scopes<'_>,
) -> Option<SyntaxNode<'a>> {
    for ancestor in node.ancestors() {
        match ancestor.kind() {
            FOR_STMT => {
                let close = ancestor.child_token(R_PAREN)?.text_range().start;
                let iterated = ancestor
                    .children()
                    .find(|c| c.kind() != PARAM && c.text_range().end <= close)
                    .map(unparen)?;
                if iterated.kind() == NAME_REF && scopes.same_var(iterated, receiver) {
                    return Some(iterated);
                }
            }
            LAMBDA_EXPR => {
                let call = call_of_lambda(ancestor)?;
                if !matches!(call.name(), Some("forEach" | "forEachIndexed")) {
                    return None;
                }
                let iterated = call.receiver().map(unparen)?;
                if iterated.kind() == NAME_REF && scopes.same_var(iterated, receiver) {
                    return Some(iterated);
                }
            }
            FUN_DECL | ANON_FUN | CLASS_BODY => return None,
            _ => {}
        }
    }
    None
}

/// Whether the statement after the change leaves the loop, so that iteration does not go on.
fn leaves_after(node: SyntaxNode<'_>) -> bool {
    let mut statement = node;
    while let Some(parent) = statement.parent() {
        if matches!(parent.kind(), BLOCK | LAMBDA_EXPR) {
            let all = statements(parent);
            let Some(at) = all.iter().position(|s| s.id() == statement.id()) else { return false };
            return all
                .get(at + 1)
                .is_some_and(|next| matches!(next.kind(), BREAK_EXPR | RETURN_EXPR | THROW_EXPR));
        }
        if !matches!(parent.kind(), DOT_EXPR | SAFE_EXPR | CALL_EXPR | PAREN_EXPR) {
            return false;
        }
        statement = parent;
    }
    false
}
