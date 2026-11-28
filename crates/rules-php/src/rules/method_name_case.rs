use tx0_php::kind::{METHOD_DECL, NAME};
use tx0_rule::Context;

use super::naming::camel;

rule! {
    /// `function get_total()` in a class: method names are written in camelCase by the
    /// common PHP coding standard (PSR-1). Magic methods, which start with two
    /// underscores, are left alone.
    MethodNameCase,
    "method-name-case",
    Strict,
    Note,
    ["style"],
    "a method name is not written in camelCase",
}

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(METHOD_DECL)
        .filter_map(|m| m.child(NAME))
        .filter(|n| {
            let text = crate::syntax::text(*n);
            !text.starts_with("__") && !camel(&text)
        })
        .collect();
    for name in found {
        let text = crate::syntax::text(name);
        cx.report(name, format!("`{text}` is not written in camelCase")).emit();
    }
}
