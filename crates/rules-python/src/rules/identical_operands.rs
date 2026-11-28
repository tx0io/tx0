use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    AND_KW, ASSERT_STMT, ATTRIBUTE_EXPR, BINARY_EXPR, BLOCK, CALL_EXPR, COMPARE_EXPR, FUNCTION_DEF, GT,
    GT_EQ, IDENT, LAMBDA_EXPR, LT, LT_EQ, MODULE, NAME, OR_KW,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::{Element, SyntaxKind, SyntaxNode};

use super::info;
use crate::syntax::{may_vary, one_line, same_tokens, unparen};

/// `a and a`, `x < x`: an operator applied to the same operand twice gives a fixed or
/// redundant result, which usually means one side was meant to be something else.
///
/// Left out are `==` and `!=`, since `x != x` is the test for a NaN; `is`, since
/// `obj.attr is obj.attr` tests that a property caches its value; and arithmetic, since
/// `x - x` tells a finite float from an infinite one. Operands that call, await or assign
/// anything may give different values each time, and operands without names are
/// constants that read as intended. A comparison inside an assertion, as in
/// `assert not x < x` or `self.assertFalse(x < x)`, tests the operator itself.
pub(crate) struct IdenticalOperands(RuleInfo);

impl IdenticalOperands {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-operands",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "both operands of an operator are the same",
        ))
    }
}

impl Default for IdenticalOperands {
    fn default() -> Self {
        Self::new()
    }
}

/// The operators whose operands are compared.
const OPERATORS: [tx0_syntax::SyntaxKind; 6] = [AND_KW, OR_KW, LT, LT_EQ, GT, GT_EQ];

impl Rule for IdenticalOperands {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut exprs: Vec<_> = cx.nodes_of(BINARY_EXPR).chain(cx.nodes_of(COMPARE_EXPR)).collect();
        exprs.sort_unstable_by_key(|n| n.id().0);
        for expr in exprs {
            if !expr.child_tokens().any(|t| OPERATORS.contains(&t.kind())) {
                continue;
            }
            let elements: Vec<Element<'_>> = expr.elements().collect();
            for (at, element) in elements.iter().enumerate() {
                let Element::Token(op) = *element else { continue };
                let operator = match op.kind() {
                    k if k == AND_KW => "and",
                    k if k == OR_KW => "or",
                    k if k == LT => "<",
                    k if k == LT_EQ => "<=",
                    k if k == GT => ">",
                    k if k == GT_EQ => ">=",
                    _ => continue,
                };
                let left = elements[..at].iter().rev().find_map(|e| e.into_node());
                let right = elements[at + 1..].iter().find_map(|e| e.into_node());
                let (Some(left), Some(right)) = (left, right) else { continue };
                let (left, right) = (unparen(left), unparen(right));
                // Comparing the tokens stops at the first difference, so it goes first: in a long
                // chain the left operand is the whole chain before it.
                if !same_tokens(left, right)
                    || !left.descendants().any(|n| n.kind() == NAME)
                    || may_vary(left)
                {
                    continue;
                }
                if expr.kind() == COMPARE_EXPR && asserted(expr) {
                    continue;
                }
                let operand = one_line(cx, left);
                cx.report(expr, format!("both operands of `{operator}` are `{operand}`")).emit();
                // One finding for the expression: a long chain of the same comparison would
                // otherwise give one for every link, all at the same place.
                break;
            }
        }
    }
}

/// Whether an expression is part of what an `assert` statement tests, or of the
/// arguments of a function whose name starts with `assert`.
fn asserted(expr: SyntaxNode<'_>) -> bool {
    expr.ancestors().take_while(|a| !BOUNDARIES.contains(&a.kind())).any(|a| {
        if a.kind() == ASSERT_STMT {
            return true;
        }
        if a.kind() != CALL_EXPR {
            return false;
        }
        let name = a.first_child().and_then(|c| match c.kind() {
            k if k == NAME => c.first_token(),
            k if k == ATTRIBUTE_EXPR => c.child_token(IDENT),
            _ => None,
        });
        name.is_some_and(|n| n.text().starts_with(b"assert"))
    })
}

/// Where the search for an enclosing assertion ends.
const BOUNDARIES: [SyntaxKind; 4] = [BLOCK, MODULE, FUNCTION_DEF, LAMBDA_EXPR];
