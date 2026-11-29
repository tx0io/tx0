use tx0_c::kind::{BINARY_EXPR, STAR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::parts::stored_width;
use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::int_width;

/// `long bytes = width * height;` with `int width, height`: the product is computed in
/// `int` and overflows there before it is widened, so the wider variable does not help.
/// Converting one operand first, `(long)width * height`, computes it in the wide type.
///
/// Both operands must be variables declared as `int` or narrower in the file, and the
/// variable stored to `long`, `long long`, `size_t` or a 64-bit type name.
pub(crate) struct NarrowProductWidened(RuleInfo);

impl NarrowProductWidened {
    pub(crate) fn new() -> Self {
        Self(info(
            "narrow-product-widened",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-190"],
            "a product of `int` values is stored in a wider type after it may already have overflowed",
        ))
    }
}

impl Default for NarrowProductWidened {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NarrowProductWidened {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.op() == STAR) else { continue };
            if !narrow(&scopes, op.left) || !narrow(&scopes, op.right) {
                continue;
            }
            let Some((width, name)) = stored_width(&scopes, expr) else { continue };
            if !width.long || !as_written(&scopes, expr) {
                continue;
            }
            cx.report(
                expr,
                format!("this product is computed in `int` and may overflow before it is stored in `{name}`"),
            )
            .note("convert one operand to the wider type first")
            .emit();
        }
    }
}

/// Whether an operand is a variable of `int` or a narrower integer type.
fn narrow(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> bool {
    scopes.decl_of(unparen(node)).and_then(|d| int_width(&d)).is_some_and(|w| !w.long && w.bits <= 32)
}
