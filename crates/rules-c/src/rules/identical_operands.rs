use tx0_c::kind::{
    AMP, AMP2, BINARY_EXPR, CARET, CAST_EXPR, EQ2, FIELD_EXPR, FLOAT_LITERAL, GT, GT_EQ, INDEX_EXPR, LT,
    LT_EQ, MINUS, NAME_REF, NEQ, PERCENT, PIPE, PIPE2, PREFIX_EXPR, SLASH, STAR,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxKind, SyntaxNode};

use super::{as_written, info, names_resolve};
use crate::scope::Scopes;
use crate::syntax::{may_vary, one_line, operation, same_tokens, unparen};
use crate::types::type_of;

/// `a == a`, `n - n`, `x && x`: an operator whose operands are the same expression gives
/// a result known in advance, or the operand itself, and one of the two operands was
/// usually meant to be something else, as in `a.x == a.x` for `a.x == b.x`.
///
/// For floating-point values `x != x` tests for NaN and `x - x` can be NaN, so the rule
/// needs to know the types: every name in the operands must be declared in the file with a
/// type that is an integer, an enum or a pointer, as far as [`crate::types`] can tell, and
/// not `volatile`, since reading a volatile object twice can give two values. No operand may
/// hold a call, which may be a macro, a cast or a floating literal, and expressions given to
/// a macro or inside `sizeof` are left alone. Operands made of constants alone, as
/// `REG_X - REG_X` for the offset of a register from a base that happens to be the same,
/// are written so on purpose.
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

/// The operators whose result is fixed or trivial for equal operands, with what it is.
const OPERATORS: [(SyntaxKind, &str); 14] = [
    (EQ2, "is always true"),
    (NEQ, "is always false"),
    (LT, "is always false"),
    (GT, "is always false"),
    (LT_EQ, "is always true"),
    (GT_EQ, "is always true"),
    (MINUS, "is always zero"),
    (SLASH, "is always one, or undefined for zero"),
    (PERCENT, "is always zero, or undefined for zero"),
    (AMP2, "is the operand itself"),
    (PIPE2, "is the operand itself"),
    (AMP, "is the operand itself"),
    (PIPE, "is the operand itself"),
    (CARET, "is always zero"),
];

impl Rule for IdenticalOperands {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let Some(&(_, result)) = OPERATORS.iter().find(|(k, _)| *k == op.op()) else { continue };
            let (left, right) = (unparen(op.left), unparen(op.right));
            if !same_tokens(left, right) || may_vary(left) || unevaluated(expr) {
                continue;
            }
            if !names_resolve(&scopes, left) || !known_integers(&scopes, left) || !as_written(&scopes, expr) {
                continue;
            }
            let text = one_line(cx, left);
            let operator = String::from_utf8_lossy(op.operator.text()).into_owned();
            cx.report(expr, format!("both operands of `{operator}` are `{text}`"))
                .note(format!("the result {result}; one of the operands was probably meant to differ"))
                .emit();
        }
    }
}

/// Whether the expression reads a variable, and every name, field, element and dereference
/// in it has a known integer, enum or pointer type that is not volatile; and nothing in it is
/// a cast or a floating literal.
fn known_integers<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'a>) -> bool {
    let mut named = false;
    for node in std::iter::once(expr).chain(expr.descendants()) {
        let kind = node.kind();
        if kind == CAST_EXPR || node.tokens().any(|t| t.kind() == FLOAT_LITERAL) {
            return false;
        }
        let access = kind == NAME_REF
            || kind == FIELD_EXPR
            || kind == INDEX_EXPR
            || (kind == PREFIX_EXPR && node.child_token(STAR).is_some());
        if access {
            named |= kind != NAME_REF || scopes.decl_of(node).is_some_and(|d| d.is_object());
            // The object of a field, an element or a dereference is read only as part of it.
            let object = node.parent().is_some_and(|p| {
                let pk = p.kind();
                let deref =
                    pk == PREFIX_EXPR && (p.child_token(STAR).is_some() || p.child_token(AMP).is_some());
                (pk == FIELD_EXPR || pk == INDEX_EXPR || deref) && p.first_child() == Some(node)
            });
            match type_of(scopes, node) {
                Some(ty) if ty.is_volatile() => return false,
                Some(ty) if object || ty.is_integer_or_pointer() => {}
                _ => return false,
            }
        }
    }
    named
}

/// Whether an expression is inside `sizeof`, `alignof`, `typeof`, `_Generic` or a builtin
/// that takes types, where it is not evaluated.
pub(crate) fn unevaluated(expr: SyntaxNode<'_>) -> bool {
    use tx0_c::kind::{ALIGNOF_EXPR, BUILTIN_EXPR, GENERIC_SELECTION, SIZEOF_EXPR, TYPEOF_SPEC};
    expr.ancestors().any(|a| {
        [SIZEOF_EXPR, ALIGNOF_EXPR, TYPEOF_SPEC, GENERIC_SELECTION, BUILTIN_EXPR].contains(&a.kind())
    })
}
