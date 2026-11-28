use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, DEFER_STMT, EXPR_STMT, FUNC_LIT, GO_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{enclosing_function, is_builtin_call, unparen};

/// `recover` stops a panic only when a deferred function calls it directly. `defer
/// recover()` defers `recover` itself, which the runtime then calls rather than a deferred
/// function, and a function literal that is called on the spot, or started with `go`, is
/// not deferred at all, so `recover` in it returns nil and the panic goes on.
///
/// Reported are `defer recover()`, and a call of `recover` whose nearest enclosing
/// function is a literal that a statement calls right away, without `defer`, or that a
/// `go` statement runs. `recover` must be the builtin.
pub(crate) struct IneffectiveRecover(RuleInfo);

impl IneffectiveRecover {
    pub(crate) fn new() -> Self {
        Self(info(
            "ineffective-recover",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`recover` is called where it always returns nil and stops no panic",
        ))
    }
}

impl Default for IneffectiveRecover {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IneffectiveRecover {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !is_builtin_call(&scopes, call, "recover") {
                continue;
            }
            let parent = call.parent();
            let message = if parent.is_some_and(|p| p.kind() == DEFER_STMT) {
                "`defer recover()` defers `recover` itself, which then stops no panic"
            } else {
                let Some(function) = enclosing_function(call).filter(|f| f.kind() == FUNC_LIT) else {
                    continue;
                };
                let Some(invocation) = function.parent().filter(|c| c.kind() == CALL_EXPR) else { continue };
                if invocation.first_child().map(unparen) != Some(function) {
                    continue;
                }
                match invocation.parent().map(tx0_syntax::SyntaxNode::kind) {
                    Some(k) if k == GO_STMT => {
                        "`recover` in a goroutine's own function stops no panic of that goroutine"
                    }
                    Some(k) if k == EXPR_STMT => {
                        "`recover` in a function literal that is called right away always returns nil"
                    }
                    _ => continue,
                }
            };
            cx.report(call, message)
                .note("only a function that is deferred and calls `recover` directly stops a panic")
                .emit();
        }
    }
}
