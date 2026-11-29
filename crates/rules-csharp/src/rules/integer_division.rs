use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, NAME, NAME_REF, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{one_line, operation, unparen};
use crate::types::{declared_type, is_integral, type_child, type_of, type_text};

/// In `double ratio = done / total;` with integer operands, the division happens in integers
/// and drops the fraction before the result is converted: 1 / 2 gives 0.0. Casting one
/// operand, as in `(double)done / total`, keeps it. Only operands whose types the file shows
/// as integral are considered.
pub(crate) struct IntegerDivision(RuleInfo);

impl IntegerDivision {
    pub(crate) fn new() -> Self {
        Self(info(
            "integer-division",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an integer division is stored in a floating-point variable and loses its fraction",
        ))
    }
}

impl Default for IntegerDivision {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IntegerDivision {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(VAR_DECLARATOR) {
            let Some(holder) = decl.parent() else { continue };
            let Some(ty) = type_child(holder).map(type_text) else { continue };
            if !matches!(ty.as_str(), "double" | "float" | "decimal") {
                continue;
            }
            let Some(init) = decl.children().filter(|c| c.kind() != NAME).last() else { continue };
            check_division(cx, init);
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            if op.operator != "=" || op.left.kind() != NAME_REF {
                continue;
            }
            // Only a division can be reported; looking up the declaration of the target
            // walks its function, so it comes last.
            if operation(unparen(op.right)).is_none_or(|d| d.operator != "/") {
                continue;
            }
            if declared_type(op.left).is_some_and(|t| matches!(t.as_str(), "double" | "float" | "decimal")) {
                check_division(cx, op.right);
            }
        }
    }
}

fn check_division(cx: &mut Context<'_>, expr: SyntaxNode<'_>) {
    let expr = unparen(expr);
    let Some(op) = operation(expr) else { return };
    if op.operator != "/" {
        return;
    }
    let integral = |e: SyntaxNode<'_>| type_of(e).is_some_and(|t| is_integral(&t));
    if integral(op.left) && integral(op.right) {
        let shown = one_line(cx, expr);
        cx.report(expr, format!("`{shown}` divides integers and drops the fraction before it is stored"))
            .note("cast one operand to a floating-point type to keep the fraction")
            .emit();
    }
}
