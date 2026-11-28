use tx0_php::kind::NAME;
use tx0_rule::Context;

use super::naming::studly;

rule! {
    /// `class order_item` or `class orderItem`: class, interface, trait and enum names are
    /// written in `StudlyCaps` by the common PHP coding standard (PSR-1), which autoloaders
    /// and readers expect.
    ClassNameCase,
    "class-name-case",
    Strict,
    Note,
    ["style"],
    "a class name is not written in StudlyCaps",
}

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = crate::syntax::CLASSES
        .into_iter()
        .flat_map(|k| cx.nodes_of(k))
        .filter_map(|c| c.child(NAME))
        .filter(|n| !studly(&crate::syntax::text(*n)))
        .collect();
    for name in found {
        let text = crate::syntax::text(name);
        cx.report(name, format!("`{text}` is not written in StudlyCaps")).emit();
    }
}
