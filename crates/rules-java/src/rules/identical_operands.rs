use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BINARY_EXPR, METHOD_CALL, VOLATILE_KW};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{
    Call, asserted, calls_named, has_name, may_vary, one_line, operation, recovered, same_tokens, unparen,
};
use crate::types::{Type, names_class, type_of, unbox};

/// `a && a`, `x < x`, `n - n`, `s.equals(s)`: an operator or comparison applied to the same
/// operand twice gives a fixed or redundant result, which usually means one side was meant
/// to be something else.
///
/// Where floating-point numbers behave differently, the operand's type must be known not
/// to be one: `x != x` is the test for NaN, and `x - x` is zero only for finite `x`, so
/// `==`, `!=`, `<=`, `>=`, `-`, `/` and `%` are reported only for operands whose declared
/// type is integral, boolean or a reference. Left out are `+` and `*`, which double and
/// square, and the shifts. Operands that call methods, create objects or assign may give
/// different values each time, and so may volatile fields; operands without names are
/// constants that read as intended. A comparison among the arguments of a method whose
/// name starts with `assert`, as in a test of `equals` itself, is left alone.
pub(crate) struct IdenticalOperands(RuleInfo);

impl IdenticalOperands {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-operands",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "both operands of an operator or comparison are the same",
        ))
    }
}

impl Default for IdenticalOperands {
    fn default() -> Self {
        Self::new()
    }
}

/// Operators whose result with equal operands does not depend on the type.
const ANY_TYPE: [&str; 7] = ["&&", "||", "<", ">", "&", "|", "^"];
/// Operators that are reported only for operands known not to be floating-point numbers.
const NOT_FLOATING: [&str; 7] = ["==", "!=", "<=", ">=", "-", "/", "%"];

impl Rule for IdenticalOperands {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        // The binary operations and the calls of `equals`, in the order of a walk.
        let mut exprs: Vec<SyntaxNode<'_>> = cx
            .nodes_of(BINARY_EXPR)
            .chain(calls_named(cx, &["equals"]).into_iter().map(|(node, _)| node))
            .collect();
        exprs.sort_unstable_by_key(|n| n.id().0);
        for expr in exprs {
            if expr.kind() == BINARY_EXPR {
                let Some(op) = operation(expr) else { continue };
                let any = ANY_TYPE.contains(&op.operator);
                if !any && !NOT_FLOATING.contains(&op.operator) {
                    continue;
                }
                let (left, right) = (unparen(op.left), unparen(op.right));
                if !same_operands(&scopes, left, right) || recovered(expr) {
                    continue;
                }
                if !any {
                    let known = type_of(&scopes, left).map(unbox);
                    if known.is_none_or(|t| t.is_floating() || t == Type::Null) {
                        continue;
                    }
                }
                let operand = one_line(cx, left);
                cx.report(expr, format!("both operands of `{}` are `{operand}`", op.operator)).emit();
            } else if expr.kind() == METHOD_CALL {
                let Some(call) = Call::of(expr) else { continue };
                let args: Vec<SyntaxNode<'_>> = call.arguments().collect();
                let pair = match (call.receiver, args.as_slice()) {
                    (Some(receiver), [arg]) if call.named("equals") => Some((receiver, *arg)),
                    (Some(class), [a, b])
                        if call.named("equals") && names_class(&scopes, class, "java.util.Objects") =>
                    {
                        Some((*a, *b))
                    }
                    _ => None,
                };
                let Some((left, right)) = pair else { continue };
                let (left, right) = (unparen(left), unparen(right));
                if !same_operands(&scopes, left, right) || recovered(expr) {
                    continue;
                }
                let operand = one_line(cx, left);
                cx.report(expr, format!("`{operand}` is compared with itself, which is always true")).emit();
            }
        }
    }
}

/// Whether two operands are the same expression of names that gives the same value each
/// time, outside the arguments of an assertion.
fn same_operands(scopes: &Scopes<'_>, left: SyntaxNode<'_>, right: SyntaxNode<'_>) -> bool {
    // Comparing the tokens stops at the first difference, so it goes first: in a long chain
    // the left operand is the whole chain before it.
    same_tokens(left, right)
        && has_name(left)
        && !may_vary(left)
        && !asserted(left)
        && !scopes.variable_of(left).is_some_and(|v| v.has_modifier(VOLATILE_KW))
}
