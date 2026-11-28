use tx0_c::kind::{COLON, CONDITIONAL_EXPR, QUESTION};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `name ?: "none"` is a GNU extension meaning `name ? name : "none"` with `name`
/// evaluated once; other compilers reject it.
pub(crate) struct ConditionalWithoutMiddle(RuleInfo);

impl ConditionalWithoutMiddle {
    pub(crate) fn new() -> Self {
        Self(info(
            "conditional-without-middle",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a conditional expression leaves out its middle operand, `a ?: b`, an extension of GNU C",
        ))
    }
}

impl Default for ConditionalWithoutMiddle {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConditionalWithoutMiddle {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(CONDITIONAL_EXPR)
            .filter(|e| {
                let mut tokens = e.child_tokens().filter(|t| t.kind() == QUESTION || t.kind() == COLON);
                let question = tokens.next();
                let colon = tokens.next();
                matches!((question, colon), (Some(q), Some(c)) if q.next_token().map(tx0_syntax::SyntaxToken::id) == Some(c.id()))
            })
            .collect();
        for expr in found {
            cx.report(expr, "`?:` without a middle operand is an extension of GNU C").emit();
        }
    }
}
