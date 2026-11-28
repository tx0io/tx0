use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{EXPR_STMT, METHOD_DECL, THIS_EXPR, YIELD_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, enclosing_body, enclosing_type, members, name};

use super::info;

/// A method with `yield return` runs only when its result is enumerated. Calling it and
/// dropping the result does nothing at all, not even the code before the first `yield`. In
/// Unity code the call was usually meant to be passed to `StartCoroutine`. The rule reports
/// a call, without receiver or on `this`, of a method of the same type whose every overload
/// with that name contains `yield`.
pub(crate) struct DiscardedIteratorCall(RuleInfo);

impl DiscardedIteratorCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "discarded-iterator-call",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an iterator method is called as a statement, so none of its body runs",
        ))
    }
}

impl Default for DiscardedIteratorCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DiscardedIteratorCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.nodes_of(YIELD_STMT).next().is_none() {
            return;
        }
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().and_then(Call::of) else { continue };
            if call.receiver.is_some_and(|r| r.kind() != THIS_EXPR) {
                continue;
            }
            let Some(ty) = enclosing_type(stmt) else { continue };
            let mut overloads = members(ty)
                .filter(|m| m.kind() == METHOD_DECL && name(*m) == Some(call.name.text()))
                .peekable();
            if overloads.peek().is_none() {
                continue;
            }
            let iterator = |m: tx0_syntax::SyntaxNode<'_>| {
                m.descendants()
                    .any(|n| n.kind() == YIELD_STMT && enclosing_body(n).is_some_and(|b| b.id() == m.id()))
            };
            if overloads.all(iterator) {
                let shown = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(
                    call.node,
                    format!(
                        "`{shown}` is an iterator; calling it without enumerating the result runs nothing"
                    ),
                )
                .emit();
            }
        }
    }
}
