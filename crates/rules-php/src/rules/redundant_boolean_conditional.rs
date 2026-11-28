use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_php::kind::{CONDITIONAL_EXPR, FALSE_KW, TRUE_KW};
use tx0_rule::{Context, Rule, replace};

use super::info;
use crate::syntax::literal_keyword;

/// `$valid ? true : false`: a conditional that picks `true` or `false` is its condition
/// converted to a boolean, and `!$x` for the reverse. The fix writes `(bool)` or `!`.
pub(crate) struct RedundantBooleanConditional(RuleInfo);

impl RedundantBooleanConditional {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-boolean-conditional",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a conditional expression picks between `true` and `false`",
        ))
    }
}

impl Rule for RedundantBooleanConditional {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let parts: Vec<_> = expr.children().collect();
            let [cond, yes, no] = parts.as_slice() else { continue };
            let (a, b) = (literal_keyword(*yes), literal_keyword(*no));
            let negated = match (a, b) {
                (Some(TRUE_KW), Some(FALSE_KW)) => false,
                (Some(FALSE_KW), Some(TRUE_KW)) => true,
                _ => continue,
            };
            let text = cx.text_of(*cond);
            let replacement = if negated { format!("!({text})") } else { format!("(bool) ({text})") };
            found.push((expr, replacement));
        }
        for (expr, replacement) in found {
            let edit = replace(expr, replacement.clone());
            cx.report(expr, "this conditional picks between `true` and `false`")
                .note("write the condition itself as a boolean")
                .fix(Applicability::Safe, format!("replace with `{replacement}`"), vec![edit])
                .emit();
        }
    }
}
