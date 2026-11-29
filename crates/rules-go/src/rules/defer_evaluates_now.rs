use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, DEFER_STMT, FUNC_LIT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, method_call, unparen};

/// `defer log.Printf("took %v", time.Since(start))`: the arguments of a deferred call are
/// evaluated when the `defer` statement runs, not when the call does, so the duration is
/// measured right at the start and is close to zero. Wrapping the call in a function
/// literal, `defer func() { ... }()`, measures at the end.
///
/// Reported are arguments of a deferred call, at any depth outside function literals,
/// that call `time.Since` or the method `Sub` on `time.Now()`, resolved through the
/// imports.
pub(crate) struct DeferEvaluatesNow(RuleInfo);

impl DeferEvaluatesNow {
    pub(crate) fn new() -> Self {
        Self(info(
            "defer-evaluates-now",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a deferred call is given an elapsed time, which is measured when `defer` runs rather than at the end",
        ))
    }
}

impl Default for DeferEvaluatesNow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeferEvaluatesNow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DEFER_STMT]).imports(&["time"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"time") {
            return;
        }
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(DEFER_STMT) {
            let Some(call) = stmt.child(CALL_EXPR) else { continue };
            let Some(found) = arguments(call).into_iter().find_map(|arg| elapsed(&scopes, arg)) else {
                continue;
            };
            let shown = cx.text_of(found).to_owned();
            cx.report(
                found,
                format!("`{shown}` is evaluated when `defer` runs, so it measures almost nothing"),
            )
            .note("defer a function literal that makes the call, so the time is taken at the end")
            .emit();
        }
    }
}

/// The first call of `time.Since` or `time.Now().Sub` inside an expression, outside
/// function literals.
fn elapsed<'a>(scopes: &Scopes<'_>, expr: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    let mut stack = vec![expr];
    while let Some(node) = stack.pop() {
        if node.kind() == FUNC_LIT {
            continue;
        }
        if node.kind() == CALL_EXPR {
            if called(scopes, node) == Some((b"time", b"Since")) {
                return Some(node);
            }
            if let Some((receiver, b"Sub")) = method_call(node)
                && called(scopes, unparen(receiver)) == Some((b"time", b"Now"))
            {
                return Some(node);
            }
        }
        let mut children: Vec<_> = node.children().collect();
        children.reverse();
        stack.extend(children);
    }
    None
}
