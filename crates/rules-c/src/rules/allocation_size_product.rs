use tx0_c::kind::{BINARY_EXPR, SIZEOF_EXPR, STAR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::facts::{Calls, constant};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `malloc(count * size)`: if the product wraps around, a small block is allocated and
/// the code that fills it writes far past its end. `calloc(count, size)` checks the
/// multiplication, and so does an explicit test before it.
///
/// A product of constants and `sizeof` only is left alone.
pub(crate) struct AllocationSizeProduct(RuleInfo);

impl AllocationSizeProduct {
    pub(crate) fn new() -> Self {
        Self(info(
            "allocation-size-product",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-190"],
            "the size given to `malloc` or `realloc` is a product that may overflow unchecked",
        ))
    }
}

impl Default for AllocationSizeProduct {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AllocationSizeProduct {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["malloc", "realloc"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"malloc", b"realloc"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let index = usize::from(call.name() == b"realloc");
            let Some(size) = args.get(index).map(|s| unparen(*s)) else { continue };
            let Some(op) = operation(size).filter(|o| size.kind() == BINARY_EXPR && o.op() == STAR) else {
                continue;
            };
            if (fixed(op.left) && fixed(op.right)) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(
                size,
                format!("the size given to `{name}` is a product that is not checked for overflow"),
            )
            .note("`calloc` checks the multiplication; otherwise test the factors first")
            .emit();
        }
    }
}

/// Whether a factor is a constant written with literals.
fn fixed(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    constant(node).is_some()
        || (node.kind() == BINARY_EXPR
            && operation(node).is_some_and(|o| o.op() == STAR && fixed(o.left) && fixed(o.right)))
        || node.kind() == SIZEOF_EXPR
}
