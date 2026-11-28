use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, FIELD_DECL, LOCAL_DECL, NAME, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{int_value, one_line, operation, unparen};
use crate::types::{type_child, type_of, type_text};

use super::info;

/// `long total = a * b;` multiplies in `int` and widens the result afterwards, so a product
/// above `int.MaxValue` has already wrapped around when it is stored. Casting one operand
/// first, `(long)a * b`, multiplies in 64 bits. The rule reports a multiplication or left
/// shift whose operands are both declared `int` (or are `int` literals, but not both) and
/// whose result initializes or is assigned to a variable declared `long` or `ulong`.
pub(crate) struct IntProductWidened(RuleInfo);

impl IntProductWidened {
    pub(crate) fn new() -> Self {
        Self(info(
            "int-product-widened",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "two `int` values are multiplied and the product is stored as `long`, after it may have overflowed",
        ))
    }
}

impl Default for IntProductWidened {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IntProductWidened {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["long"]) {
            return;
        }
        let mut found = Vec::new();
        for decl in cx.nodes_of(VAR_DECLARATOR) {
            let Some(holder) = decl.parent().filter(|p| p.kind() == LOCAL_DECL || p.kind() == FIELD_DECL)
            else {
                continue;
            };
            let Some(ty) = type_child(holder).map(type_text) else { continue };
            if ty != "long" && ty != "ulong" {
                continue;
            }
            if let Some(init) = decl.children().filter(|c| c.kind() != NAME).last() {
                found.push(init);
            }
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            if op.operator == "=" && matches!(type_of(op.left).as_deref(), Some("long" | "ulong")) {
                found.push(op.right);
            }
        }
        for expr in found {
            let expr = unparen(expr);
            let Some(op) = operation(expr) else { continue };
            if op.operator != "*" && op.operator != "<<" {
                continue;
            }
            if !(int_operand(op.left) && int_operand(op.right))
                || (int_value(op.left).is_some() && int_value(op.right).is_some())
            {
                continue;
            }
            let shown = one_line(cx, expr);
            cx.report(expr, format!("`{shown}` is computed in `int` and may overflow before it is widened"))
                .note("cast one operand to `long` first")
                .emit();
        }
    }
}

fn int_operand(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    type_of(expr).as_deref() == Some("int") && int_value(expr).is_none_or(|v| i32::try_from(v).is_ok())
}
