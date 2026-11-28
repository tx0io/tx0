use tx0_cpp::kind::{FALSE_KW, LITERAL, NULLPTR_KW, STRING_CONCAT, THROW_EXPR, TRUE_KW};

use crate::cxx::text;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `throw 42;` or `throw "failed";` throws a value that handlers for `std::exception` do not
/// catch and that carries no type to dispatch on. An exception class, such as
/// `std::runtime_error`, holds the message and fits the usual handlers.
pub(crate) struct ThrowLiteral(RuleInfo);

impl ThrowLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "throw-literal",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a number, character or string literal is thrown instead of an exception object",
        ))
    }
}

impl Default for ThrowLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThrowLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for throw in cx.nodes_of(THROW_EXPR) {
            let Some(operand) = throw.first_child().map(unparen) else { continue };
            let literal = operand.kind() == STRING_CONCAT
                || (operand.kind() == LITERAL
                    && operand
                        .first_token()
                        .is_some_and(|t| ![TRUE_KW, FALSE_KW, NULLPTR_KW].contains(&t.kind())));
            if !literal {
                continue;
            }
            let value = text(cx, operand);
            cx.report(throw, format!("`{value}` is thrown as the exception"))
                .note("throw an exception object, as `std::runtime_error`, which handlers of `std::exception` catch")
                .emit();
        }
    }
}
