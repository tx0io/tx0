use tx0_cpp::kind::{AMP, CAPTURE, FUNCTION_DEF, IDENT, LAMBDA_CAPTURE, LAMBDA_EXPR, RETURN_STMT};

use crate::cxx::enclosing_function;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A lambda that captures by reference keeps references to the variables of the function
/// that made it; returned from that function, it refers to objects that no longer exist.
/// Capturing by value, or by move, keeps the values alive with the lambda.
pub(crate) struct LambdaReturnedWithReferenceCaptures(RuleInfo);

impl LambdaReturnedWithReferenceCaptures {
    pub(crate) fn new() -> Self {
        Self(info(
            "lambda-returned-with-reference-captures",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-562"],
            "a function returns a lambda that captures its locals or parameters by reference, which dangle once it returns",
        ))
    }
}

impl Default for LambdaReturnedWithReferenceCaptures {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LambdaReturnedWithReferenceCaptures {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("[&") {
            return;
        }
        for stmt in cx.nodes_of(RETURN_STMT) {
            let Some(lambda) = stmt.first_child().map(unparen).filter(|v| v.kind() == LAMBDA_EXPR) else {
                continue;
            };
            if enclosing_function(stmt).is_none_or(|f| f.kind() != FUNCTION_DEF) {
                continue;
            }
            let Some(captures) = lambda.child(LAMBDA_CAPTURE) else { continue };
            let by_reference = captures.children().filter(|c| c.kind() == CAPTURE).any(|c| {
                let tokens: Vec<_> = c.child_tokens().collect();
                matches!(tokens.as_slice(), [amp] if amp.kind() == AMP)
                    || matches!(tokens.as_slice(), [amp, name] if amp.kind() == AMP && name.kind() == IDENT)
            });
            if !by_reference {
                continue;
            }
            cx.report(
                captures,
                "the returned lambda captures by reference variables that end with the function",
            )
            .note("capture by value, or move the values into the lambda")
            .emit();
        }
    }
}
