use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_python::kind::{
    ELIF_CLAUSE, GENERATOR_EXPR, IF_STMT, NAMED_EXPR, PAREN_EXPR, RETURN_STMT, TUPLE_EXPR, WHILE_STMT,
    YIELD_EXPR,
};
use tx0_rule::{Context, Rule, replace};

use super::info;

/// `if (ready):` and `return (value)` carry parentheses that Python does not need, a habit
/// from languages whose syntax does. Parentheses that span several lines, hold a tuple, a
/// `yield` or `:=`, or follow the keyword without a space are left alone. The fix removes
/// them and is safe.
pub(crate) struct ParenthesizedCondition(RuleInfo);

impl ParenthesizedCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "parenthesized-condition",
            Tier::Strict,
            Level::Note,
            &["style"],
            "the condition of `if`, `elif` or `while`, or the value of `return`, is wrapped in parentheses that do nothing",
        ))
    }
}

impl Default for ParenthesizedCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParenthesizedCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [IF_STMT, ELIF_CLAUSE, WHILE_STMT, RETURN_STMT] {
            for stmt in cx.nodes_of(kind) {
                let Some(value) = stmt.first_child().filter(|v| v.kind() == PAREN_EXPR) else { continue };
                // `return(x)` and `if(x)` need a space once the parentheses go.
                let spaced = value.first_token().is_some_and(|t| t.leading_trivia().next().is_some());
                let Some(inner) = value.first_child() else { continue };
                let text = cx.text_of(value);
                let plain =
                    ![TUPLE_EXPR, YIELD_EXPR, NAMED_EXPR, GENERATOR_EXPR, PAREN_EXPR].contains(&inner.kind());
                if spaced && plain && !text.contains('\n') {
                    found.push((stmt, value, inner));
                }
            }
        }
        found.sort_by_key(|(_, v, _)| v.id());
        for (stmt, value, inner) in found {
            let what = if stmt.kind() == RETURN_STMT { "the value of `return`" } else { "this condition" };
            let edit = replace(value, cx.text_of(inner));
            cx.report(value, format!("the parentheses around {what} do nothing"))
                .fix(Applicability::Safe, "remove the parentheses", vec![edit])
                .emit();
        }
    }
}
