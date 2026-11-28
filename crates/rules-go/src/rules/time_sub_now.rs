use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{ARG_LIST, CALL_EXPR, IDENT, NAME, SELECTOR_EXPR};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Decl, Scopes, Target};
use crate::syntax::{may_vary, unparen};

/// `time.Now().Sub(t)`, which `time.Since(t)` says directly, and `t.Sub(time.Now())`,
/// which is `time.Until(t)`.
///
/// `Since` and `Until` are defined as these expressions. The argument of `Sub` is a
/// `time.Time`, so `time.Since(t)` always fits; it evaluates `t` before reading the clock
/// rather than after, so its fix is safe only when `t` calls nothing. For `Until`, the
/// receiver must be a variable declared as a `time.Time`, since other types, such as
/// those that embed one, have a `Sub` method too.
pub(crate) struct TimeSubNow(RuleInfo);

impl TimeSubNow {
    pub(crate) fn new() -> Self {
        Self(info(
            "time-sub-now",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a difference with `time.Now()` can be written with `time.Since` or `time.Until`",
        ))
    }
}

impl Default for TimeSubNow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TimeSubNow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["time"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"time") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, argument)) = sub(call) else { continue };
            let (function, operand, applicability) = if let Some(package) = now(&scopes, receiver) {
                let safe = if may_vary(argument) { Applicability::Unsafe } else { Applicability::Safe };
                (format!("{}.Since", cx.text_of(package)), argument, safe)
            } else if let Some(package) = now(&scopes, argument).filter(|_| is_time(&scopes, receiver)) {
                (format!("{}.Until", cx.text_of(package)), receiver, Applicability::Safe)
            } else {
                continue;
            };
            let replacement = format!("{function}({})", cx.text_of(operand));
            cx.report(call, format!("this can be written as `{replacement}`"))
                .fix(applicability, format!("call `{function}`"), vec![replace(call, replacement)])
                .emit();
        }
    }
}

/// The receiver and the argument of `receiver.Sub(argument)`.
fn sub(call: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, SyntaxNode<'_>)> {
    let selector = call.first_child().filter(|n| n.kind() == SELECTOR_EXPR)?;
    if selector.child_token(IDENT)?.text() != b"Sub" {
        return None;
    }
    let mut args = call.child(ARG_LIST)?.children();
    let argument = args.next()?;
    args.next().is_none().then_some((selector.first_child()?, argument))
}

/// The package name in `time.Now()`, if `expr` is that call.
fn now<'a>(scopes: &Scopes<'_>, expr: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    let expr = unparen(expr);
    let callee = expr.first_child().filter(|_| expr.kind() == CALL_EXPR)?;
    if expr.child(ARG_LIST)?.children().next().is_some() || scopes.imported(callee) != Some((b"time", b"Now"))
    {
        return None;
    }
    callee.first_child()
}

/// Whether an expression is a variable declared with the type `time.Time`.
fn is_time(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() != NAME {
        return false;
    }
    match scopes.resolve(expr) {
        Target::Decl(Decl { ty: Some(ty), .. }) => scopes.imported(ty) == Some((b"time", b"Time")),
        _ => false,
    }
}
