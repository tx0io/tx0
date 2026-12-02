use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_python::kind::{BANG_EQ, COMPARE_EXPR, EQ_EQ, IN_KW, IS_KW, NOT_KW, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::Element;

use crate::syntax::unparen;

use super::info;

/// `not a == b`, `not x in items` and `not x is None` have direct forms: `a != b`,
/// `x not in items` and `x is not None`, which read in one go. Comparisons with `<` and
/// the like are left alone, since for some values, such as NaN and sets, the opposite
/// operator does not mean the negation. The fix writes the opposite operator; it is safe for
/// `in` and `is`, and unsafe for `==` and `!=`, whose methods a class may define
/// independently.
pub(crate) struct NegatedComparison(RuleInfo);

impl NegatedComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "negated-comparison",
            Tier::All,
            Level::Note,
            &["style"],
            "`not` is applied to a comparison that has an operator for the opposite test",
        ))
    }
}

impl Default for NegatedComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegatedComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[UNARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for unary in cx.nodes_of(UNARY_EXPR) {
            if unary.first_token().is_none_or(|t| t.kind() != NOT_KW) {
                continue;
            }
            let Some(compare) = unary.first_child().map(unparen).filter(|c| c.kind() == COMPARE_EXPR) else {
                continue;
            };
            // `def __ne__(self, o): return not (self == o)`: the opposite operator would call the
            // method itself, so `self != o` recurses forever
            if in_comparison_method(unary) {
                continue;
            }
            let elements: Vec<Element<'_>> = compare.elements().collect();
            let ops: Vec<_> = elements
                .iter()
                .filter_map(|e| if let Element::Token(t) = e { Some(*t) } else { None })
                .collect();
            let nodes: Vec<_> = compare.children().collect();
            let [left, right] = nodes.as_slice() else { continue };
            let kinds: Vec<_> = ops.iter().map(|t| t.kind()).collect();
            let (opposite, safe) = match kinds.as_slice() {
                [k] if *k == EQ_EQ => ("!=", false),
                [k] if *k == BANG_EQ => ("==", false),
                [k] if *k == IN_KW => ("not in", true),
                [k] if *k == IS_KW => ("is not", true),
                [a, b] if *a == NOT_KW && *b == IN_KW => ("in", true),
                [a, b] if *a == IS_KW && *b == NOT_KW => ("is", true),
                _ => continue,
            };
            let fixed = format!("{} {opposite} {}", cx.text_of(*left), cx.text_of(*right));
            let applicability = if safe { Applicability::Safe } else { Applicability::Unsafe };
            cx.report(unary, format!("`not` negates a comparison; `{opposite}` tests the opposite directly"))
                .fix(applicability, format!("write `{opposite}`"), vec![replace(unary, fixed)])
                .emit();
        }
    }
}

/// The node is inside one of the methods that define a comparison operator.
fn in_comparison_method(node: tx0_syntax::SyntaxNode<'_>) -> bool {
    crate::api::enclosing_function(node)
        .and_then(|def| def.child_token(tx0_python::kind::IDENT))
        .is_some_and(|name| {
            matches!(
                name.text(),
                b"__eq__" | b"__ne__" | b"__lt__" | b"__le__" | b"__gt__" | b"__ge__" | b"__contains__"
            )
        })
}
