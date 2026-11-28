use tx0_php::kind::{CLASS_BODY, CONST_DECL, CONST_ITEM, NAME};
use tx0_rule::Context;

use super::naming::upper;

rule! {
    /// `const maxItems = 3;` in a class: class constants are written in uppercase with
    /// underscores by the common PHP coding standard (PSR-1), so they stand out from
    /// properties and methods. Enum cases are left alone.
    ConstantNameCase,
    "constant-name-case",
    Strict,
    Note,
    ["style"],
    "a class constant is not written in uppercase",
}

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(CONST_DECL)
        .filter(|d| d.parent().is_some_and(|p| p.kind() == CLASS_BODY))
        .flat_map(|d| d.children().filter(|c| c.kind() == CONST_ITEM))
        .filter_map(|i| i.child(NAME))
        .filter(|n| !upper(&crate::syntax::text(*n)))
        .collect();
    for name in found {
        let text = crate::syntax::text(name);
        cx.report(name, format!("`{text}` is not written in uppercase")).emit();
    }
}
