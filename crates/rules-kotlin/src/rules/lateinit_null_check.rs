use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// A `lateinit` property has a type that admits no `null`. Before it is assigned, reading
/// it throws `UninitializedPropertyAccessException`; it never reads as `null`. So
/// `if (adapter == null)` does not test whether the property was set: it is always false
/// once the property is set and throws before. `::adapter.isInitialized` is the test that
/// was meant.
///
/// Reported for `==` and `!=` with `null` on a `lateinit` property of the file, by name or
/// as `this.name`.
pub(crate) struct LateinitNullCheck(RuleInfo);

impl LateinitNullCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "lateinit-compared-with-null",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `lateinit` property is compared with `null`, which it never is, as reading it unassigned throws",
        ))
    }
}

impl Default for LateinitNullCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LateinitNullCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("lateinit") || !cx.text_has("null") {
            return;
        }
        let scopes = Scopes::of(cx);
        for node in cx.nodes_of(BINARY_EXPR) {
            if !operator(node).is_some_and(|op| matches!(op.kind(), EQ2 | NEQ)) {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            let subject = if is_literal(right, &[NULL_KW]) {
                left
            } else if is_literal(left, &[NULL_KW]) {
                right
            } else {
                continue;
            };
            let Some(name) = lateinit_name(&scopes, subject) else { continue };
            cx.report(node, format!("`{name}` is `lateinit` and never `null`; reading it unassigned throws"))
                .note(format!("test `::{name}.isInitialized` instead"))
                .emit();
        }
    }
}

/// The name of the `lateinit` property an expression reads, if it reads one.
fn lateinit_name(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<String> {
    let expr = unparen(expr);
    if !matches!(expr.kind(), NAME_REF | DOT_EXPR) {
        return None;
    }
    let var = scopes.var_of(expr)?;
    let decl = scopes.node(var.decl);
    (decl.kind() == PROPERTY_DECL && has_modifier(decl, LATEINIT_KW)).then(|| var.name.clone())
}
