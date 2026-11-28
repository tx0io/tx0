use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::{BLOCK, EXPR_STMT, LAMBDA_EXPR, RETURN_STMT};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use super::support::has_comment;

/// `x -> { return x * 2; }` wraps a single expression in a block and a `return`. The
/// expression alone, `x -> x * 2`, says the same with less to read. The same holds for a
/// block with a single expression statement. The fix writes the expression form. For an
/// expression statement it is unsafe: a lambda whose expression has a value also fits
/// functional interfaces that return one, which can change the overload a call picks.
pub(crate) struct LambdaReturnBlock(RuleInfo);

impl LambdaReturnBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "lambda-block-body",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a lambda body is a block with a single statement where an expression would do",
        ))
    }
}

impl Default for LambdaReturnBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LambdaReturnBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LAMBDA_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for lambda in cx.nodes_of(LAMBDA_EXPR) {
            let Some(body) = lambda.children().last().filter(|b| b.kind() == BLOCK) else { continue };
            let mut statements = body.children();
            let (Some(only), None) = (statements.next(), statements.next()) else { continue };
            let expression = match only.kind() {
                k if k == RETURN_STMT => only.first_child(),
                k if k == EXPR_STMT => only.first_child(),
                _ => None,
            };
            if let Some(expression) = expression
                && !has_comment(body)
            {
                found.push((body, expression, only.kind() == RETURN_STMT));
            }
        }
        for (body, expression, returns) in found {
            let text = cx.text_of(expression).to_owned();
            cx.report(body, "this lambda body can be the expression alone")
                .fix(applicability(returns), "use the expression as the body", vec![replace(body, text)])
                .emit();
        }
    }
}

fn applicability(returns: bool) -> Applicability {
    if returns { Applicability::Safe } else { Applicability::Unsafe }
}
