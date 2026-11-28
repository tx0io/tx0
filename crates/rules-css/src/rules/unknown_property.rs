//! A property that CSS does not define, usually a misspelling such as `colr` or
//! `text-algin`. The browser drops the declaration. Vendor-prefixed properties, custom
//! properties, preprocessor variables and descriptors of at-rules such as `@font-face` are
//! left alone.

use tx0_rule::Context;

use crate::data::{DESCRIPTORS, PROPERTIES, listed, unprefixed};
use crate::syntax::{Decl, enclosing_at_rule};
use tx0_css::kind::DECLARATION;

declare!(
    UnknownProperty,
    "unknown-property",
    Recommended,
    ["bug"],
    "a declaration uses a property that does not exist"
);

/// The known property one edit away from a name, if any.
pub(crate) fn closest(name: &str) -> Option<&'static str> {
    PROPERTIES.iter().copied().find(|p| super::one_edit(name, p))
}

fn check(cx: &mut Context<'_>) {
    let decls: Vec<_> = cx.nodes_of(DECLARATION).filter_map(Decl::of).collect();
    for decl in decls {
        let name = decl.name();
        if name.is_empty() || decl.is_variable() || name.starts_with("--") || unprefixed(&name).1 {
            continue;
        }
        if !name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') || listed(PROPERTIES, &name) {
            continue;
        }
        if listed(DESCRIPTORS, &name)
            || enclosing_at_rule(decl.node)
                .is_some_and(|a| a != "media" && a != "supports" && a != "container" && a != "layer")
        {
            continue;
        }
        let hint = closest(&name).map(|p| format!("; `{p}` was probably meant")).unwrap_or_default();
        cx.report(decl.property, format!("`{name}` is not a CSS property{hint}")).emit();
    }
}
