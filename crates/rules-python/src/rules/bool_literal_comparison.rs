use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BANG_EQ, COMPARE_EXPR, EQ_EQ, FALSE_KW, LITERAL, TRUE_KW};
use tx0_rule::{Context, Rule, Triggers};

use crate::syntax::unparen;

use super::info;

/// `if done == True:` adds a comparison to what `if done:` already tests, and
/// `flag != False` says `flag` the long way. For values that are not `bool` the two differ:
/// `1 == True` holds but `2 == True` does not, so write what is meant, the value itself, its
/// negation with `not`, or `is True` where only the object `True` counts.
pub(crate) struct BoolLiteralComparison(RuleInfo);

impl BoolLiteralComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "bool-literal-comparison",
            Tier::All,
            Level::Note,
            &["style"],
            "a value is compared with `True` or `False` using `==` or `!=`",
        ))
    }
}

impl Default for BoolLiteralComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoolLiteralComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPARE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for compare in cx.nodes_of(COMPARE_EXPR) {
            let ops: Vec<_> = compare.child_tokens().map(tx0_syntax::SyntaxToken::kind).collect();
            let [op] = ops.as_slice() else { continue };
            if *op != EQ_EQ && *op != BANG_EQ {
                continue;
            }
            if crate::syntax::builds_query(compare) {
                continue;
            }
            let literal = compare.children().map(unparen).find(|c| {
                c.kind() == LITERAL
                    && c.first_token().is_some_and(|t| t.kind() == TRUE_KW || t.kind() == FALSE_KW)
            });
            if let Some(literal) = literal {
                let value = cx.text_of(literal).to_owned();
                cx.report(compare, format!("comparing with `{value}` restates the truth test")).emit();
            }
        }
    }
}
