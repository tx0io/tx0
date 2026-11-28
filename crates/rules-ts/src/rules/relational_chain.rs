use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::BINARY_EXPR;

use super::info;
use crate::syntax::{flow_file, one_line, operation, recovered};

/// `0 < x < 10`: comparisons do not chain in JavaScript. The left comparison gives `true`
/// or `false`, which the right one compares as `1` or `0`, so `0 < x < 10` holds for
/// every `x`. `0 < x && x < 10` was meant.
///
/// Reported are `<`, `<=`, `>` and `>=` whose left operand, without parentheses, is itself
/// one of them pointing the same way. Mixed chains such as `a < b > c` and files marked
/// `@flow` are left alone, since there they are usually type arguments.
pub(crate) struct RelationalChain(RuleInfo);

impl RelationalChain {
    pub(crate) fn new() -> Self {
        Self(info(
            "relational-chain",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`a < b < c` compares the boolean result of `a < b` with `c`",
        ))
    }
}

impl Default for RelationalChain {
    fn default() -> Self {
        Self::new()
    }
}

const RELATIONAL: [&str; 4] = ["<", "<=", ">", ">="];

impl Rule for RelationalChain {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| RELATIONAL.contains(&o.operator)) else { continue };
            let Some(inner) = operation(op.left).filter(|o| RELATIONAL.contains(&o.operator)) else {
                continue;
            };
            // `f<T>(x)` in a Flow file reads as `f < T > (x)`; a real chain points one way.
            if inner.operator.starts_with('<') != op.operator.starts_with('<')
                || flow_file(cx.text())
                || recovered(expr)
            {
                continue;
            }
            let meant = format!(
                "{} && {} {} {}",
                one_line(cx, op.left),
                one_line(cx, inner.right),
                op.operator,
                one_line(cx, op.right)
            );
            cx.report(expr, format!("comparisons do not chain; did you mean `{meant}`?")).emit();
        }
    }
}
