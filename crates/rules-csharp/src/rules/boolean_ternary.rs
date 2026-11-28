use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::CONDITIONAL_EXPR;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::one_line;

/// `done ? true : false` is `done`, and `done ? false : true` is `!done`.
pub(crate) struct BooleanTernary(RuleInfo);

impl BooleanTernary {
    pub(crate) fn new() -> Self {
        Self(info(
            "boolean-ternary",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a conditional expression yields `true` and `false`, which is its condition",
        ))
    }
}

impl Default for BooleanTernary {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BooleanTernary {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let parts: Vec<SyntaxNode<'_>> = expr.children().collect();
            let [cond, a, b] = parts.as_slice() else { continue };
            let (a, b) = (a.text(), b.text());
            let negated = match (a, b) {
                (b"true", b"false") => false,
                (b"false", b"true") => true,
                _ => continue,
            };
            let shown = one_line(cx, *cond);
            let simpler = if negated { format!("!({shown})") } else { shown };
            cx.report(expr, format!("this is `{simpler}`")).emit();
        }
    }
}
