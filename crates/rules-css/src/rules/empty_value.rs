//! A declaration without a value, as `color: ;`. The browser drops it. Custom properties,
//! which may be empty, are left alone.

use tx0_css::kind::DECLARATION;
use tx0_rule::Context;

use crate::syntax::Decl;

declare!(EmptyValue, "empty-value", Default, ["bug"], "a declaration has no value");

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(DECLARATION)
        .filter_map(Decl::of)
        .filter(|d| !d.name().is_empty() && !d.name().starts_with("--") && !d.is_variable())
        .filter(|d| d.value.is_none_or(|v| v.token_ids().is_empty()))
        .filter(|d| d.node.child_token(tx0_css::kind::COLON).is_some())
        .collect();
    for decl in found {
        cx.report(decl.node, format!("`{}` has no value", decl.name())).emit();
    }
}
