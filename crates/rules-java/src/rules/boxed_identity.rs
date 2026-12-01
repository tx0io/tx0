use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::reference_comparison::{compared_with_equals, comparisons};
use crate::scope::Scopes;
use crate::syntax::{asserted, operation, recovered, unparen};
use crate::types::Type;
use crate::types::type_of;
use tx0_java::kind::{BINARY_EXPR, CLASS_DECL, FIELD_ACCESS};
use tx0_syntax::SyntaxNode;

/// `count == limit` with two `Integer` variables compares references: it is true for small
/// values, which `Integer.valueOf` caches, and false for larger ones with the same value.
/// `equals`, or comparing the unboxed values, compares the numbers.
///
/// Both operands must be known to be of the same box among `Integer`, `Long`, `Short`,
/// `Byte`, `Character`, `Float` and `Double`; `Boolean` has only two values that are
/// usually shared. A comparison that is only a shortcut before `equals` on the same
/// operands is left alone, and so are comparisons in assertions. A field of another object
/// of a class this file declares counts with its declared type, as in `id == other.id`. Code sometimes compares
/// boxes by reference on purpose, as with a sentinel object, so the rule is not in the
/// default tier.
pub(crate) struct BoxedIdentity(RuleInfo);

impl BoxedIdentity {
    pub(crate) fn new() -> Self {
        Self(info(
            "boxed-identity",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "boxed numbers are compared with `==` or `!=`, which compare references",
        ))
    }
}

impl Default for BoxedIdentity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoxedIdentity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let boxed = |t: Type| t.is_boxed() && t != Type::Class("java.lang.Boolean");
        for (expr, operator, left, right) in comparisons(cx, boxed) {
            if crate::types::type_of(&scopes, left) != crate::types::type_of(&scopes, right) {
                continue;
            }
            let (left, right) = (cx.one_line(left), cx.one_line(right));
            cx.report(
                expr,
                format!("`{left} {operator} {right}` compares the references of two boxed numbers"),
            )
            .note("equal numbers can be different objects; `equals` compares the values")
            .emit();
        }
        for (expr, operator, left, right) in field_comparisons(cx, &scopes) {
            let (left, right) = (cx.one_line(left), cx.one_line(right));
            cx.report(
                expr,
                format!("`{left} {operator} {right}` compares the references of two boxed numbers"),
            )
            .note("equal numbers can be different objects; `equals` compares the values")
            .emit();
        }
    }
}

/// Comparisons where one side is a field of another object of a class this file declares,
/// as `id == other.id` in `equals`, and both sides are of the same box.
fn field_comparisons<'a>(
    cx: &Context<'a>,
    scopes: &Scopes<'a>,
) -> Vec<(SyntaxNode<'a>, &'a str, SyntaxNode<'a>, SyntaxNode<'a>)> {
    let mut out = Vec::new();
    if !cx.text_has(".") {
        return out;
    }
    let classes: Vec<SyntaxNode<'a>> = cx.nodes_of(CLASS_DECL).collect();
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(op) = operation(expr) else { continue };
        if op.operator != "==" && op.operator != "!=" {
            continue;
        }
        let (left, right) = (unparen(op.left), unparen(op.right));
        if left.kind() != FIELD_ACCESS && right.kind() != FIELD_ACCESS {
            continue;
        }
        let ty = |e: SyntaxNode<'a>| other_field_type(scopes, &classes, e).or_else(|| type_of(scopes, e));
        let (Some(a), Some(b)) = (ty(left), ty(right)) else { continue };
        // Comparisons that `type_of` settles on both sides are the first pass's.
        if type_of(scopes, left).is_some() && type_of(scopes, right).is_some() {
            continue;
        }
        if a != b || !a.is_boxed() || a == Type::Class("java.lang.Boolean") {
            continue;
        }
        if recovered(expr) || asserted(expr) || compared_with_equals(expr, left, right) {
            continue;
        }
        out.push((expr, op.operator, left, right));
    }
    out
}

/// The type of `other.field`, where `other` is a variable declared with a class of this file
/// that declares `field`.
fn other_field_type(scopes: &Scopes<'_>, classes: &[SyntaxNode<'_>], expr: SyntaxNode<'_>) -> Option<Type> {
    if expr.kind() != FIELD_ACCESS {
        return None;
    }
    let receiver = unparen(expr.first_child()?);
    let field = expr.last_token().filter(|t| tx0_java::kind::NAME_TOKENS.contains(t.kind()))?;
    let var = scopes.variable_of(receiver)?;
    let class_name =
        var.ty.filter(|t| t.kind() == tx0_java::kind::CLASS_TYPE).and_then(crate::decl::simple_name)?;
    let class = classes.iter().find(|c| crate::decl::name(**c) == Some(class_name))?;
    let member = scopes.member(*class, field.text())?;
    crate::types::variable_type(scopes, member)
}
