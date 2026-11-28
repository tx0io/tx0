use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, LAMBDA_EXPR};
use tx0_rule::{Context, Rule};

use super::support::{Lines, info_with, limit};

/// A lambda is read in the middle of the expression it is passed to. A long one pushes the
/// rest of that expression out of sight, and has no name to say what it does; a method,
/// passed as a method reference, has one.
///
/// Counted are the lines of code of a lambda's block body. A lambda above the parameter
/// `max-lines`, 20 by default, is reported, and lambdas inside it are not.
pub(crate) struct LongLambda(RuleInfo);

impl LongLambda {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-lambda",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a lambda body has more lines of code than the limit",
            &[("max-lines", ParamValue::Integer(20), "the most lines of code a lambda body may have")],
        ))
    }
}

impl Default for LongLambda {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongLambda {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max-lines");
        let lines = Lines::of(cx);
        let mut found = Vec::new();
        let mut reported_end = 0;
        for lambda in cx.nodes_of(LAMBDA_EXPR) {
            if lambda.text_range().start < reported_end {
                continue;
            }
            let Some(body) = lambda.children().last().filter(|b| b.kind() == BLOCK) else { continue };
            let count = lines.code(body);
            if count > max {
                reported_end = lambda.text_range().end;
                found.push((lambda, count));
            }
        }
        for (lambda, count) in found {
            // The parameters, so that the finding does not span the whole body.
            let at = lambda.first_child().unwrap_or(lambda);
            cx.report(at, format!("this lambda has {count} lines of code, more than {max}")).emit();
        }
    }
}
