use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{EXPR_STMT, METHOD_DECL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, enclosing_type, in_async, members, name};
use crate::types::{type_child, type_text};

use super::info;

/// Inside an `async` method, a call such as `SaveAsync();` on its own starts work whose end
/// nobody waits for and whose exceptions nobody sees; the method may return before the work
/// is done. Code that means to fire and forget usually says so with `_ = SaveAsync();`, which
/// this rule leaves alone, as are methods of the same type with that name that return
/// `void`, and `NUnit`'s `Assert.ThrowsAsync` and `Assert.CatchAsync`, which wait for the
/// task themselves.
pub(crate) struct UnawaitedAsyncCall(RuleInfo);

impl UnawaitedAsyncCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "unawaited-async-call",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `async` method calls a method ending in `Async` as a statement, without awaiting or keeping its task",
        ))
    }
}

impl Default for UnawaitedAsyncCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnawaitedAsyncCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["async"]) {
            return;
        }
        let nunit = super::unawaited_throws_assertion::nunit(cx.text());
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().and_then(Call::of) else { continue };
            let name = call.name.text();
            if !name.ends_with(b"Async") || name == b"Async" || !in_async(stmt) || void_here(stmt, name) {
                continue;
            }
            // NUnit's `Assert.ThrowsAsync` and `Assert.CatchAsync` wait for the task themselves.
            let receiver = call.receiver.map(tx0_syntax::SyntaxNode::text).unwrap_or_default();
            if nunit && receiver.ends_with(b"Assert") && matches!(name, b"ThrowsAsync" | b"CatchAsync") {
                continue;
            }
            let shown = String::from_utf8_lossy(name).into_owned();
            cx.report(call.node, format!("the task of `{shown}` is neither awaited nor kept"))
                .note("await it, or write `_ =` to show that it is meant to run on its own")
                .emit();
        }
    }
}

fn void_here(stmt: SyntaxNode<'_>, method: &[u8]) -> bool {
    enclosing_type(stmt).is_some_and(|ty| {
        members(ty).any(|m| {
            m.kind() == METHOD_DECL
                && name(m) == Some(method)
                && type_child(m).map(type_text).as_deref() == Some("void")
        })
    })
}
