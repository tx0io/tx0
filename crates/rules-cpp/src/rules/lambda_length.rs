use tx0_config::{RuleInfo, Tier};
use tx0_cpp::kind::{COMPOUND_STMT, LAMBDA_EXPR};
use tx0_rule::{Context, Rule};

/// A long lambda is a function without a name, defined in the middle of another one, and
/// cannot be tested or read on its own. The parameter `max` sets the number of lines a lambda
/// body may span; past that, a named function reads better.
pub(crate) struct LambdaLength(RuleInfo);

impl LambdaLength {
    pub(crate) fn new() -> Self {
        Self(super::info_with(
            "lambda-length",
            Tier::All,
            &["maintainability"],
            "a lambda's body is longer than the limit, which hides a function inside an expression",
            &[("max", 40, "lines a lambda body may span")],
        ))
    }
}

impl Default for LambdaLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LambdaLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let text = cx.text();
        for lambda in cx.nodes_of(LAMBDA_EXPR) {
            let Some(body) = lambda.child(COMPOUND_STMT) else { continue };
            let range = body.text_range();
            let lines =
                text.get(range.start as usize..range.end as usize).unwrap_or_default().matches('\n').count()
                    + 1;
            if i64::try_from(lines).unwrap_or(i64::MAX) <= max {
                continue;
            }
            cx.report(
                lambda.child(tx0_cpp::kind::LAMBDA_CAPTURE).unwrap_or(lambda),
                format!("the lambda spans {lines} lines, more than {max}"),
            )
            .note("move the body into a named function")
            .emit();
        }
    }
}
