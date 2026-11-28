use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BINARY_EXPR, GT, GT_EQ, LT, LT_EQ, NAME, TYPE_NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Decl, Scopes, Target};
use crate::syntax::{int_value, is_builtin_call, operator, unparen};

/// `len(s) < 0` is always false and `len(s) >= 0` always true, since lengths are never
/// negative; the same holds for `cap` and for variables of unsigned types. Usually a
/// different bound or a different operand was meant, such as `len(s) <= 0` or the signed
/// value before a conversion.
///
/// One operand must be the literal `0` and the other a call of the builtin `len` or `cap`,
/// or a variable declared in the file with a written unsigned type such as `uint` or
/// `uint32`.
pub(crate) struct ImpossibleSignCheck(RuleInfo);

impl ImpossibleSignCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "impossible-sign-check",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a length or an unsigned number is compared with zero in a way that is always true or always false",
        ))
    }
}

impl Default for ImpossibleSignCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImpossibleSignCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for compare in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(compare) else { continue };
            if ![LT, GT_EQ, GT, LT_EQ].contains(&op) {
                continue;
            }
            let mut operands = compare.children().map(unparen);
            let (Some(left), Some(right), None) = (operands.next(), operands.next(), operands.next()) else {
                continue;
            };
            let (left, right) = (&left, &right);
            let zero = |e: SyntaxNode<'_>| int_value(e) == Some(0);
            // `x < 0` and `0 > x` are always false, `x >= 0` and `0 <= x` always true.
            let (subject, always) = if zero(*right) && (op == LT || op == GT_EQ) {
                (*left, op == GT_EQ)
            } else if zero(*left) && (op == GT || op == LT_EQ) {
                (*right, op == LT_EQ)
            } else {
                continue;
            };
            let Some(what) = never_negative(&scopes, subject) else { continue };
            let text = cx.text_of(subject).to_owned();
            cx.report(compare, format!("`{text}` is {what}, so this is always {always}")).emit();
        }
    }
}

/// Why an expression is never negative, if it is: a length, a capacity or an unsigned
/// variable.
fn never_negative(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<&'static str> {
    if is_builtin_call(scopes, expr, "len") || is_builtin_call(scopes, expr, "cap") {
        return Some("never negative");
    }
    if expr.kind() != NAME {
        return None;
    }
    let Target::Decl(Decl { ty: Some(ty), .. }) = scopes.resolve(expr) else { return None };
    let unsigned = ty.kind() == TYPE_NAME
        && matches!(
            scopes.resolve_type_name(ty),
            Target::Builtin("uint" | "uint8" | "uint16" | "uint32" | "uint64" | "uintptr" | "byte")
        );
    unsigned.then_some("unsigned")
}
