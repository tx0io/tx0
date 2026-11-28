use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BINARY_EXPR, CLASS_TYPE, IDENT, LITERAL, NULL_KW};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{asserted, one_line, operation, recovered, unparen};

/// `if (result == null)` where `result` is an `Optional`: an `Optional` stands for a value
/// that may be absent so that it is never null itself. Comparing it with `null` usually
/// means `isEmpty()` or `isPresent()` was meant, or that something returns `null` where it
/// should return `Optional.empty()`.
///
/// The variable must be declared in this file as `Optional`, `OptionalInt`, `OptionalLong`
/// or `OptionalDouble` of `java.util`. Code that uses `null` on purpose as a third state,
/// as a cache does for a value not yet looked up, or that checks a parameter callers might
/// pass as `null`, is not wrong, so the rule is in the strict tier.
pub(crate) struct OptionalNullComparison(RuleInfo);

impl OptionalNullComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "optional-null-comparison",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `Optional` is compared with `null`",
        ))
    }
}

impl Default for OptionalNullComparison {
    fn default() -> Self {
        Self::new()
    }
}

const OPTIONALS: [&str; 4] =
    ["java.util.Optional", "java.util.OptionalDouble", "java.util.OptionalInt", "java.util.OptionalLong"];

impl Rule for OptionalNullComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|op| op.operator == "==" || op.operator == "!=") else {
                continue;
            };
            let value = if null(op.right) {
                op.left
            } else if null(op.left) {
                op.right
            } else {
                continue;
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let declared = scopes.variable_of(value).filter(|v| !v.array).and_then(|v| v.ty);
            let Some(ty) = declared.filter(|t| t.kind() == CLASS_TYPE) else { continue };
            let mut names = ty.child_tokens().filter(|t| t.kind() == IDENT);
            let (Some(name), None) = (names.next(), names.next()) else { continue };
            if !OPTIONALS.iter().any(|q| scopes.type_is(name.text(), q)) || asserted(expr) || recovered(expr)
            {
                continue;
            }
            let shown = one_line(cx, unparen(value));
            let test = if op.operator == "==" { "isEmpty()" } else { "isPresent()" };
            cx.report(
                expr,
                format!(
                    "`{shown}` is an `{}`, which should never be null",
                    String::from_utf8_lossy(name.text())
                ),
            )
            .note(format!("to test for a value, call `{shown}.{test}`"))
            .emit();
        }
    }
}

fn null(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == NULL_KW)
}
