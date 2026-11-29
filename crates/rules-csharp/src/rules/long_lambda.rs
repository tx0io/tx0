use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_csharp::kind::{ANONYMOUS_METHOD, LAMBDA_EXPR};
use tx0_rule::{Context, Rule};

use crate::syntax::{code_lines, report_token};

use super::info;

/// A long lambda hides a function without a name inside an expression; its parameters and
/// captured variables are hard to follow and it cannot be tested on its own. A named method
/// or local function says what it does. The length is counted in lines of code, as for
/// methods; the maximum is the parameter `max_lines`, 20 by default.
pub(crate) struct LongLambda(RuleInfo);

impl LongLambda {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "long-lambda",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "a lambda or anonymous method has more lines of code than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_lines".to_owned(),
            default: ParamValue::Integer(20),
            description: "the most lines of code a lambda may have".to_owned(),
        }];
        Self(info)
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
        let max = usize::try_from(cx.integer("max_lines")).unwrap_or(usize::MAX);
        let text = cx.text();
        for kind in [LAMBDA_EXPR, ANONYMOUS_METHOD] {
            for lambda in cx.nodes_of(kind) {
                // No more lines can hold code than the node spans; counting its line breaks
                // is cheaper than walking the tokens.
                #[allow(clippy::naive_bytecount, reason = "no crates; the compiler vectorizes this count")]
                let breaks = lambda.text().iter().filter(|b| **b == b'\n').count();
                if breaks < max {
                    continue;
                }
                let lines = code_lines(text, lambda);
                if lines > max {
                    let Some(first) = lambda.first_token() else { continue };
                    report_token(
                        cx,
                        first,
                        lambda,
                        format!("this lambda has {lines} lines of code, more than {max}"),
                    )
                    .emit();
                }
            }
        }
    }
}
