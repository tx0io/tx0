use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{LAMBDA_EXPR, NAME, RETURN_STMT};
use tx0_rule::{Context, Rule};

use super::metrics::{methods, walk};
use super::support::{info_with, limit, name_of};

/// A method that returns from many places has many exits to keep in mind, and code added
/// at its end may not run on every path.
///
/// Counted are the `return` statements of the method itself, not those of lambdas or of
/// classes declared inside it. The limit is the parameter `max`, 5 by default.
pub(crate) struct TooManyReturns(RuleInfo);

impl TooManyReturns {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "return-count",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "the number of `return` statements in a method is above the limit",
            &[("max", ParamValue::Integer(5), "the most `return` statements a method may have")],
        ))
    }
}

impl Default for TooManyReturns {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TooManyReturns {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max");
        for method in methods(cx) {
            let mut count = 0;
            walk(method, &mut |node| {
                if node.kind() == RETURN_STMT
                    && node.ancestors().take_while(|a| *a != method).all(|a| a.kind() != LAMBDA_EXPR)
                {
                    count += 1;
                }
            });
            if count <= max {
                continue;
            }
            let name = name_of(method).unwrap_or("this method").to_owned();
            cx.report(
                method.child(NAME).unwrap_or(method),
                format!("`{name}` has {count} `return` statements, more than {max}"),
            )
            .emit();
        }
    }
}
