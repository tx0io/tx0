use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{IDENT, LAMBDA_EXPR};
use tx0_rule::{Context, Rule};

use super::info;

/// Inside a lambda, `__func__` is the name of the lambda's `operator()`, usually printed as
/// `operator()`, so a log message or assertion text loses the function it came from. The
/// name is captured from outside the lambda instead.
pub(crate) struct FunctionNameInLambda(RuleInfo);

impl FunctionNameInLambda {
    pub(crate) fn new() -> Self {
        Self(info(
            "function-name-in-lambda",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`__func__` or `__FUNCTION__` is used inside a lambda, where it names the lambda's call operator and not the enclosing function",
        ))
    }
}

impl Default for FunctionNameInLambda {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionNameInLambda {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("__func__") && !cx.text().contains("__FUNCTION__") {
            return;
        }
        for lambda in cx.nodes_of(LAMBDA_EXPR) {
            let Some(body) = lambda.child(tx0_cpp::kind::COMPOUND_STMT) else { continue };
            for token in body
                .tokens()
                .filter(|t| t.kind() == IDENT && matches!(t.text(), b"__func__" | b"__FUNCTION__"))
            {
                // The nearest lambda around the token is this one.
                if token.parent().ancestors().find(|a| a.kind() == LAMBDA_EXPR) != Some(lambda) {
                    continue;
                }
                let written = String::from_utf8_lossy(token.text());
                cx.report(
                    token.parent(),
                    format!("`{written}` in a lambda names the lambda's call operator"),
                )
                .note("capture the name outside the lambda, as `[name = __func__]`")
                .emit();
            }
        }
    }
}
