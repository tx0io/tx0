use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{ASSIGN_EXPR, BINARY_EXPR, DECLARATOR};
use tx0_syntax::SyntaxNode;

use super::support::initializer;
use crate::scope::{Scopes, type_child};
use crate::syntax::{one_line, operation, unparen};
use crate::types::{Type, declared_type, type_of};

/// `long bytes = count * size;` multiplies two `int`s in `int` arithmetic and widens the
/// result to `long` only afterwards, so a product above 2^31 has already wrapped around.
/// Casting one operand, as in `(long) count * size`, makes the multiplication itself use
/// `long`, as the promotion rules of the language specification say.
///
/// Reported is a `long` variable initialized with, or assigned, a product of operands of
/// type `int` or narrower that reads at least one variable.
pub(crate) struct IntProductWidened(RuleInfo);

impl IntProductWidened {
    pub(crate) fn new() -> Self {
        Self(info(
            "int-product-widened",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "two ints are multiplied and the result is stored in a long, after it may already have overflowed",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECLARATOR, ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        let narrow_product = |e: SyntaxNode<'_>| {
            let e = unparen(e);
            let Some(op) = operation(e).filter(|o| e.kind() == BINARY_EXPR && o.operator == "*") else {
                return false;
            };
            let int = |x: SyntaxNode<'_>| type_of(&scopes, x).is_some_and(Type::is_int_like);
            int(op.left) && int(op.right) && crate::syntax::has_name(e)
        };
        for declarator in cx.nodes_of(DECLARATOR) {
            let Some(init) = initializer(declarator) else { continue };
            let long = declarator.parent().and_then(type_child).and_then(|t| declared_type(&scopes, t))
                == Some(Type::Long);
            if long && narrow_product(init) {
                found.push(unparen(init));
            }
        }
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.operator == "=") else { continue };
            if type_of(&scopes, op.left) == Some(Type::Long) && narrow_product(op.right) {
                found.push(unparen(op.right));
            }
        }
        found.sort_by_key(|n| n.id());
        for node in found {
            let text = one_line(cx, node);
            cx.report(
                node,
                format!("`{text}` is computed in `int` and may overflow before it is widened to `long`"),
            )
            .emit();
        }
    }
}
