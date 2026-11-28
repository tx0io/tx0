use tx0_c::kind::{ASSIGN_EXPR, EQ, FIELD_EXPR, INDEX_EXPR, NAME_REF, PREFIX_EXPR, STAR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, names_resolve};
use crate::scope::Scopes;
use crate::syntax::{may_vary, one_line, operation, same_tokens, unparen};
use crate::types::type_of;

/// `p->len = p->len;`, `a[i] = a[i];`: assigning something to itself does nothing, and
/// usually stands for an assignment to something else, as `p->len = len`.
///
/// A plain variable assigned to itself, `x = x;`, is left alone: it is a common way to
/// silence a compiler's warning about an unused parameter or a variable that may be used
/// before it is set.
///
/// Every name in the target must be declared in the file, so that no macro hides a call or
/// a different object behind it. Writing a `volatile` object back to itself can be the
/// point, as with a hardware register, so the type of the target must show that it is not
/// volatile. Targets that call something, which may be a macro, are left alone, and so is
/// everything given to a macro.
pub(crate) struct SelfAssignment(RuleInfo);

impl SelfAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-assignment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value is assigned to itself",
        ))
    }
}

impl Default for SelfAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.op() != EQ {
                continue;
            }
            let (target, value) = (unparen(op.left), unparen(op.right));
            if !same_tokens(target, value)
                || !is_lvalue(target)
                || target.kind() == NAME_REF
                || may_vary(target)
            {
                continue;
            }
            let volatile = type_of(&scopes, target).is_none_or(|t| t.is_volatile());
            if volatile || !names_resolve(&scopes, target) || !as_written(&scopes, expr) {
                continue;
            }
            let text = one_line(cx, target);
            cx.report(expr, format!("`{text}` is assigned to itself"))
                .note("assigning a value to itself has no effect; another value was probably meant")
                .emit();
        }
    }
}

/// Whether an expression names an object: a name, a field, an element or a dereference.
fn is_lvalue(expr: SyntaxNode<'_>) -> bool {
    match expr.kind() {
        k if k == NAME_REF || k == FIELD_EXPR || k == INDEX_EXPR => true,
        k if k == PREFIX_EXPR => expr.child_token(STAR).is_some(),
        _ => false,
    }
}
