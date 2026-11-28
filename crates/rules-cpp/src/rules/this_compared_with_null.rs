use tx0_cpp::kind::{BANG, BINARY_EXPR, EQ2, NEQ, PREFIX_EXPR, THIS_EXPR};

use crate::syntax::{operation, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A member function called through a null pointer is undefined behaviour, so `this` is never
/// null in a valid program and compilers remove checks such as `if (this == nullptr)`. The
/// check belongs at the call site.
pub(crate) struct ThisComparedWithNull(RuleInfo);

impl ThisComparedWithNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "this-compared-with-null",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`this` is compared with null, which the compiler may assume false since calling a member through a null pointer is undefined",
        ))
    }
}

impl Default for ThisComparedWithNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThisComparedWithNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("this") {
            return;
        }
        let null = |n: tx0_syntax::SyntaxNode<'_>| {
            let n = unparen(n);
            n.kind() == tx0_cpp::kind::LITERAL && matches!(n.text(), b"nullptr" | b"0")
                || (n.kind() == tx0_cpp::kind::NAME_REF && n.text() == b"NULL")
        };
        for this in cx.nodes_of(THIS_EXPR) {
            let mut outer = this;
            while let Some(p) = outer.parent().filter(|p| p.kind() == tx0_cpp::kind::PAREN_EXPR) {
                outer = p;
            }
            let Some(parent) = outer.parent() else { continue };
            let compared = match parent.kind() {
                k if k == BINARY_EXPR => operation(parent).is_some_and(|o| {
                    (o.op() == EQ2 || o.op() == NEQ)
                        && ((unparen(o.left) == this && null(o.right))
                            || (unparen(o.right) == this && null(o.left)))
                }),
                k if k == PREFIX_EXPR => parent.child_token(BANG).is_some(),
                _ => false,
            };
            if compared {
                cx.report(parent, "`this` is compared with null, which compilers may treat as always false")
                    .note("check the pointer before calling the member function")
                    .emit();
            }
        }
    }
}
