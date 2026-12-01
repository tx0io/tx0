use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::facts::constant_of;
use super::info;
use crate::scope::Scopes;
use crate::syntax::{operation, recovered, unparen};

/// `x == Double.NaN` is always false and `x != Double.NaN` always true: NaN compares
/// unequal to every value, itself included, and `<`, `<=`, `>` and `>=` with it are false
/// as well. The comparison was meant to find out whether `x` is NaN, which only
/// `Double.isNaN(x)` or `Float.isNaN(x)` tells.
///
/// Reported are the comparison operators with `Double.NaN` or `Float.NaN` as an operand.
/// The fix for `==` and `!=` calls `isNaN`; it changes what the code does, from a constant
/// to the test that was meant, so it is offered as unsafe.
pub(crate) struct ComparedWithNan(RuleInfo);

impl ComparedWithNan {
    pub(crate) fn new() -> Self {
        Self(info(
            "compared-with-nan",
            Tier::Strict,
            Level::Error,
            &["bug"],
            "a value is compared with `NaN`, which equals nothing, itself included",
        ))
    }
}

impl Default for ComparedWithNan {
    fn default() -> Self {
        Self::new()
    }
}

/// The class whose `NaN` an expression names, `Double` or `Float`.
fn nan_of(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<&'static str> {
    if constant_of(scopes, expr, "java.lang.Double") == Some(b"NaN".as_slice()) {
        return Some("Double");
    }
    (constant_of(scopes, expr, "java.lang.Float") == Some(b"NaN".as_slice())).then_some("Float")
}

impl Rule for ComparedWithNan {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR]).tokens(&["NaN"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !matches!(op.operator, "==" | "!=" | "<" | "<=" | ">" | ">=") || recovered(expr) {
                continue;
            }
            let (left, right) = (unparen(op.left), unparen(op.right));
            let (class, other) = match (nan_of(&scopes, left), nan_of(&scopes, right)) {
                (Some(_), Some(_)) | (None, None) => continue,
                (Some(class), None) => (class, right),
                (None, Some(class)) => (class, left),
            };
            let other = cx.text_of(other).to_owned();
            found.push((expr, op.operator.to_owned(), class, other));
        }
        for (expr, operator, class, other) in found {
            let outcome = if operator == "!=" { "always true" } else { "always false" };
            let mut report = cx
                .report(expr, format!("this comparison with `{class}.NaN` is {outcome}"))
                .note(format!("NaN equals no value, itself included; `{class}.isNaN(x)` tests for it"));
            if operator == "==" || operator == "!=" {
                let negation = if operator == "!=" { "!" } else { "" };
                let replacement = format!("{negation}{class}.isNaN({other})");
                report = report.fix(
                    Applicability::Unsafe,
                    format!("use `{class}.isNaN`"),
                    vec![replace(expr, replacement)],
                );
            }
            report.emit();
        }
    }
}
