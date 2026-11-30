use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    AMP, BINARY_EXPR, CARET, EQ, FUNCTIONAL_CAST, INIT_DECLARATOR, LITERAL, LT2, MINUS, PERCENT, PIPE, PLUS,
    PREFIX_EXPR, REFERENCE_DECLARATOR, SLASH, STAR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::cxx::std_calls;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `const int &limit = std::min(size, n + 1);`: `std::min`, `std::max` and `std::clamp`
/// return a reference to one of their arguments. When that argument is a temporary, as
/// `n + 1` or a literal, it is destroyed at the end of the declaration, and the reference
/// dangles from the next statement on; reading it is undefined.
///
/// ```cpp
/// const int &limit = std::max(count, 16);
/// use(limit);   // 16 no longer exists
/// ```
///
/// Declaring the variable as a value, `const int limit = std::max(count, 16);`, keeps a
/// copy. The rule reports references, `&` or `&&`, initialized by such a call with a
/// literal, an arithmetic expression or a functional cast among the arguments.
pub(crate) struct ReferenceToTemporaryFromMinMax(RuleInfo);

impl ReferenceToTemporaryFromMinMax {
    pub(crate) fn new() -> Self {
        Self(info(
            "reference-to-temporary-from-min-max",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-416"],
            "a reference is bound to the result of `std::min`, `std::max` or `std::clamp` with a temporary argument",
        ))
    }
}

impl Default for ReferenceToTemporaryFromMinMax {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReferenceToTemporaryFromMinMax {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (call, name) in std_calls(cx, &["min", "max", "clamp"]) {
            let Some(init) = call.call.parent().filter(|p| p.kind() == INIT_DECLARATOR) else { continue };
            if init.child_token(EQ).is_none() || init.children().last() != Some(call.call) {
                continue;
            }
            let Some(declarator) = init.first_child().filter(|d| d.kind() == REFERENCE_DECLARATOR) else {
                continue;
            };
            let Some(arguments) = call.arguments() else { continue };
            if arguments.len() < 2 {
                continue;
            }
            let Some(temporary) = arguments.iter().copied().find(|a| temporary(*a)) else { continue };
            if !as_written(&scopes, init) {
                continue;
            }
            let variable = crate::syntax::declarator_name(declarator)
                .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                .unwrap_or_default();
            let shown = crate::cxx::text(cx, temporary);
            cx.report(
                init,
                format!(
                    "`{variable}` refers to what `std::{name}` returns, which may be the temporary `{shown}`"
                ),
            )
            .note(
                "the temporary is destroyed at the end of the declaration; declare the variable without `&`",
            )
            .emit();
        }
    }
}

/// Whether an argument is a temporary: a literal, an arithmetic expression or a
/// functional cast such as `T(x)`.
fn temporary(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        k if k == LITERAL => expr.first_token().is_some_and(|t| t.kind() != tx0_cpp::kind::STRING_LITERAL),
        k if k == FUNCTIONAL_CAST => true,
        k if k == PREFIX_EXPR => expr.child_token(MINUS).is_some() || expr.child_token(PLUS).is_some(),
        k if k == BINARY_EXPR => operation(expr)
            .is_some_and(|o| [PLUS, MINUS, STAR, SLASH, PERCENT, LT2, AMP, PIPE, CARET].contains(&o.op())),
        _ => false,
    }
}
