use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;

/// `var name: String = "" set(value) { name = value.trim() }` calls the setter again from
/// inside the setter, and `val size: Int get() = size` calls the getter from the getter: both
/// recurse until the stack overflows. Inside an accessor, `field` is the stored value.
pub(crate) struct RecursiveAccessor(RuleInfo);

impl RecursiveAccessor {
    pub(crate) fn new() -> Self {
        Self(info(
            "recursive-property-accessor",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a property's getter reads the property, or its setter assigns it, instead of `field`",
        ))
    }
}

impl Default for RecursiveAccessor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RecursiveAccessor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for accessor in cx.nodes_of(PROPERTY_ACCESSOR) {
            // In an extension property, the name usually means a member of the receiver.
            let Some(property) =
                accessor.parent().filter(|p| p.kind() == PROPERTY_DECL && p.child(RECEIVER_TYPE).is_none())
            else {
                continue;
            };
            let Some(var) = scopes.declared_by(property) else { continue };
            let setter = accessor.child_token(SET_KW).is_some();
            let getter = accessor.child_token(GET_KW).is_some();
            let mut found = None;
            if getter {
                found = var.reads.iter().map(|&r| scopes.node(r)).find(|r| {
                    let called = r.parent().is_some_and(|p| p.kind() == CALL_EXPR);
                    !called
                        && r.ancestors().any(|a| a.id() == accessor.id())
                        && !in_nested_function(*r, accessor)
                });
            }
            if setter && found.is_none() {
                found = var.writes.iter().map(|&w| scopes.node(w)).find(|w| {
                    w.ancestors().any(|a| a.id() == accessor.id()) && !in_nested_function(*w, accessor)
                });
            }
            let Some(found) = found else { continue };
            let what = if setter { "setter assigns" } else { "getter reads" };
            cx.report(found, format!("the {what} `{}` itself, which recurses forever", var.name))
                .note("use `field` for the stored value")
                .emit();
        }
    }
}

/// Whether a node is in a lambda, object or local function inside the accessor, where a read
/// may run later and not recurse.
fn in_nested_function(node: SyntaxNode<'_>, accessor: SyntaxNode<'_>) -> bool {
    node.ancestors()
        .take_while(|a| a.id() != accessor.id())
        .any(|a| matches!(a.kind(), LAMBDA_EXPR | OBJECT_LITERAL | ANON_FUN | FUN_DECL))
}
