use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    BANG_EQ, CALL_EXPR, COMPARE_EXPR, CONDITIONAL_EXPR, ELIF_CLAUSE, EQ_EQ, GT, IF_STMT, LITERAL, WHILE_STMT,
};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{builtin_callee, only_argument};
use crate::scope::Scopes;

use super::info;

/// `if len(items) == 0:` and `if len(items) > 0:` test emptiness, which `if not items:` and
/// `if items:` do directly for every builtin container. For arrays and data frames, whose
/// truth value is ambiguous, the length test is right, so the rule is in the strict tier.
/// Reported are comparisons of a call of the builtin `len` with `0` using `==`, `!=` or `>`,
/// in conditions of `if`, `elif`, `while` and conditional expressions.
pub(crate) struct LengthTestAgainstZero(RuleInfo);

impl LengthTestAgainstZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "length-test-against-zero",
            Tier::Strict,
            Level::Note,
            &["style"],
            "the length of a value is compared with zero where its truth value says the same",
        ))
    }
}

impl Default for LengthTestAgainstZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LengthTestAgainstZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPARE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for compare in cx.nodes_of(COMPARE_EXPR) {
            let parts: Vec<_> = compare.children().collect();
            let ops: Vec<_> = compare.child_tokens().map(tx0_syntax::SyntaxToken::kind).collect();
            let ([left, right], [op]) = (parts.as_slice(), ops.as_slice()) else { continue };
            if ![EQ_EQ, BANG_EQ, GT].contains(op) || right.kind() != LITERAL || right.text() != b"0" {
                continue;
            }
            if left.kind() != CALL_EXPR || only_argument(*left).is_none() {
                continue;
            }
            let in_condition = compare.parent().is_some_and(|p| {
                ([IF_STMT, ELIF_CLAUSE, WHILE_STMT].contains(&p.kind()) && p.first_child() == Some(compare))
                    || (p.kind() == CONDITIONAL_EXPR && p.children().nth(1) == Some(compare))
            });
            if !in_condition {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if builtin_callee(scopes, *left) == Some("len") {
                let how = if *op == EQ_EQ { "`not x`" } else { "`x`" };
                cx.report(compare, format!("this tests emptiness through the length; {how} says the same"))
                    .emit();
            }
        }
    }
}
