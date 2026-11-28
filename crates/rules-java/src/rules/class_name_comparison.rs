use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{LITERAL, STRING_LITERAL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, calls_named, unparen};

/// `shape.getClass().getName().equals("com.example.Circle")` tests the class by its name:
/// two classes of the same name loaded by different class loaders pass, a renamed or
/// moved class silently fails, and subclasses never match. `shape instanceof Circle` or
/// `shape.getClass() == Circle.class` compares the classes themselves.
///
/// Reported when the name of `getClass()` is compared with a string literal through
/// `equals`.
pub(crate) struct ClassNameComparison(RuleInfo);

impl ClassNameComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "class-name-comparison",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a class is identified by comparing its name with a string literal",
        ))
    }
}

impl Default for ClassNameComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassNameComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["equals"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (expr, call) in calls_named(cx, &["equals"]) {
            if !call.named("equals") || call.arg_count() != 1 {
                continue;
            }
            let (Some(receiver), Some(arg)) = (call.receiver, call.arguments().next()) else { continue };
            let pair = (class_name(receiver) && string(arg)) || (string(receiver) && class_name(arg));
            if !pair {
                continue;
            }
            cx.report(expr, "the class is identified by its name")
                .note("compare the class itself, with `instanceof` or `==` on `Class` objects")
                .emit();
        }
    }
}

/// Whether an expression is `x.getClass().getName()` or `getSimpleName()`.
fn class_name(expr: SyntaxNode<'_>) -> bool {
    let Some(call) = Call::of(unparen(expr)) else { return false };
    if !(call.named("getName") || call.named("getSimpleName")) || call.arg_count() != 0 {
        return false;
    }
    call.receiver
        .and_then(|r| Call::of(unparen(r)))
        .is_some_and(|c| c.named("getClass") && c.arg_count() == 0)
}

fn string(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == STRING_LITERAL)
}
