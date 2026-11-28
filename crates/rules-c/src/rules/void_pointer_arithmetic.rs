use tx0_c::kind::{
    ASSIGN_EXPR, BINARY_EXPR, MINUS, MINUS_EQ, MINUS2, PLUS, PLUS_EQ, PLUS2, POSTFIX_EXPR, PREFIX_EXPR,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::operation;
use crate::types::{Base, type_of};

/// `void *p; p + 4`: standard C has no arithmetic on `void *`, since `void` has no size;
/// GNU C counts in bytes. Converting to `char *` or `unsigned char *` is portable.
pub(crate) struct VoidPointerArithmetic(RuleInfo);

impl VoidPointerArithmetic {
    pub(crate) fn new() -> Self {
        Self(info(
            "void-pointer-arithmetic",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "arithmetic is done on a `void *`, an extension of GNU C",
        ))
    }
}

impl Default for VoidPointerArithmetic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VoidPointerArithmetic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let void_pointer = |n: tx0_syntax::SyntaxNode<'_>| {
            type_of(&scopes, n)
                .is_some_and(|t| t.derived.len() == 1 && t.is_pointer() && t.base == Base::Void)
        };
        let mut found = Vec::new();
        for kind in [BINARY_EXPR, ASSIGN_EXPR] {
            for expr in cx.nodes_of(kind) {
                let Some(op) = operation(expr) else { continue };
                let k = op.op();
                let candidate = match kind {
                    _ if kind == BINARY_EXPR => {
                        (k == PLUS && (void_pointer(op.left) || void_pointer(op.right)))
                            || (k == MINUS && void_pointer(op.left) && !void_pointer(op.right))
                    }
                    _ => (k == PLUS_EQ || k == MINUS_EQ) && void_pointer(op.left),
                };
                if candidate {
                    found.push(expr);
                }
            }
        }
        for kind in [PREFIX_EXPR, POSTFIX_EXPR] {
            for expr in cx.nodes_of(kind) {
                if expr.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2)
                    && expr.first_child().is_some_and(void_pointer)
                {
                    found.push(expr);
                }
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for expr in found {
            if super::as_written(&scopes, expr) {
                cx.report(expr, "this arithmetic on a `void *` is an extension of GNU C").emit();
            }
        }
    }
}
