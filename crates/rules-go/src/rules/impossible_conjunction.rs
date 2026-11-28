use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{AMP_AMP, BINARY_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::comparison::{chain_root, pairs, satisfiable};
use crate::scope::Scopes;
use crate::syntax::one_line;

/// `if n > 10 && n < 5` or `if kind == "a" && kind == "b"`: no value is in both ranges, or
/// equal to two different constants, so the condition is always false and its branch
/// never runs. Usually `||` was meant, or a bound is wrong.
///
/// Reported are chains of `&&` in which the same expression, without calls or receives, is
/// compared with `==`, `<`, `<=`, `>` or `>=` to integer literals, or with `==` to
/// constant strings, in ways no value satisfies together. Bounds are compared as real
/// numbers, so `x > 1 && x < 2`, which a float can satisfy, is left alone.
pub(crate) struct ImpossibleConjunction(RuleInfo);

impl ImpossibleConjunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "impossible-conjunction",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a condition requires one value to meet two comparisons that no value meets together",
        ))
    }
}

impl Default for ImpossibleConjunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImpossibleConjunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !chain_root(expr, AMP_AMP) {
                continue;
            }
            for (a, b) in pairs(&scopes, expr, AMP_AMP) {
                if satisfiable(&a, &b) != Some(false) {
                    continue;
                }
                let subject = one_line(cx, a.subject);
                cx.report(
                    expr,
                    format!("no value of `{subject}` meets both comparisons, so this is always false"),
                )
                .emit();
                break;
            }
        }
    }
}
