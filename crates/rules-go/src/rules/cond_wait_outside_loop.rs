use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    CALL_EXPR, FIELD_DECL, FOR_STMT, FUNC_DECL, FUNC_LIT, IDENT, NAME, SELECTOR_EXPR, VAR_SPEC,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, method_call, unparen};

/// ```go
/// q.mu.Lock()
/// if len(q.items) == 0 {
///     q.cond.Wait()
/// }
/// item := q.items[0]
/// ```
/// `sync.Cond.Wait` can return without the condition being true: another goroutine may
/// have taken the item first, and `Broadcast` wakes every waiter. The condition is checked
/// again after each wake-up, in a `for` loop around `Wait`.
///
/// Reported is a call `Wait()` on a variable or field whose name the file declares with
/// the type `sync.Cond` or `*sync.Cond`, resolved through the imports, when the call is not
/// inside a `for` loop of its function.
pub(crate) struct CondWaitOutsideLoop(RuleInfo);

impl CondWaitOutsideLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "cond-wait-outside-loop",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "`sync.Cond.Wait` is called without a loop that checks the condition again",
        ))
    }
}

impl Default for CondWaitOutsideLoop {
    fn default() -> Self {
        Self::new()
    }
}

/// The names that the file declares as fields or variables of type `sync.Cond`.
fn cond_names<'a>(cx: &Context<'a>, scopes: &Scopes<'_>) -> Vec<&'a [u8]> {
    let mut names = Vec::new();
    for decl in cx.nodes_of(FIELD_DECL).chain(cx.nodes_of(VAR_SPEC)) {
        let Some(ty) = decl.children().find(|c| c.kind() != tx0_go::kind::LITERAL) else { continue };
        let ty = if ty.kind() == tx0_go::kind::POINTER_TYPE { ty.first_child().unwrap_or(ty) } else { ty };
        if scopes.imported(ty) == Some((b"sync", b"Cond")) {
            names
                .extend(decl.child_tokens().filter(|t| t.kind() == IDENT).map(tx0_syntax::SyntaxToken::text));
        }
    }
    names
}

/// The name a receiver ends with: `c` in `c`, `cond` in `q.cond`.
fn last_name(receiver: SyntaxNode<'_>) -> Option<&[u8]> {
    let receiver = unparen(receiver);
    match receiver.kind() {
        k if k == NAME => Some(receiver.text()),
        k if k == SELECTOR_EXPR => receiver.child_token(IDENT).map(tx0_syntax::SyntaxToken::text),
        _ => None,
    }
}

impl Rule for CondWaitOutsideLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"sync") || !cx.text().contains("Cond") {
            return;
        }
        let scopes = Scopes::of(cx);
        let names = cond_names(cx, &scopes);
        if names.is_empty() {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, b"Wait")) = method_call(call) else { continue };
            if !arguments(call).is_empty() || !last_name(receiver).is_some_and(|n| names.contains(&n)) {
                continue;
            }
            let in_loop = call
                .ancestors()
                .take_while(|a| a.kind() != FUNC_DECL && a.kind() != FUNC_LIT)
                .any(|a| a.kind() == FOR_STMT);
            if !in_loop {
                cx.report(call, "`Wait` may return before the condition holds")
                    .note("call `Wait` in a `for` loop that checks the condition")
                    .emit();
            }
        }
    }
}
