use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{MINUS2, PLUS2, POSTFIX_EXPR, RETURN_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::{is_local, one_line, unparen};

use super::info;

/// `return count++;` returns the old value and then increments a variable that goes out of
/// scope with the return, so the increment has no effect. For a local variable or a
/// by-value parameter this is never what was meant; `return count + 1;` or `return
/// ++count;` says what is wanted.
pub(crate) struct ReturnedPostfixIncrement(RuleInfo);

impl ReturnedPostfixIncrement {
    pub(crate) fn new() -> Self {
        Self(info(
            "returned-postfix-increment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a local variable is returned with a postfix `++` or `--`, so the change is lost",
        ))
    }
}

impl Default for ReturnedPostfixIncrement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnedPostfixIncrement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["++", "--"]) {
            return;
        }
        for ret in cx.nodes_of(RETURN_STMT) {
            let Some(expr) = ret.first_child().map(unparen) else { continue };
            if expr.kind() != POSTFIX_EXPR
                || !expr.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2)
            {
                continue;
            }
            let Some(target) = expr.first_child() else { continue };
            if !is_local(target) {
                continue;
            }
            let shown = one_line(cx, expr);
            cx.report(expr, format!("`return {shown}` returns the old value and loses the change")).emit();
        }
    }
}
