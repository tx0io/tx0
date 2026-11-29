//! A property set twice in one block to different values, with other declarations
//! between them. Only the later one applies. Pairs written next to each other are left
//! alone, since that is how fallbacks for older browsers are written, and so are values
//! with vendor prefixes or variables.

use tx0_css::kind::BLOCK;
use tx0_rule::Context;

use crate::syntax::{declarations, dialect};

declare!(
    PropertySetTwice,
    "property-set-twice",
    Recommended,
    ["bug"],
    "a block sets a property twice, apart, to different values"
);

fn check(cx: &mut Context<'_>) {
    let dialect = dialect(cx);
    let blocks: Vec<_> = cx.nodes_of(BLOCK).collect();
    for block in blocks {
        let decls: Vec<_> = declarations(block).collect();
        for (i, decl) in decls.iter().enumerate() {
            let name = decl.name();
            if name.is_empty() || decl.is_variable() || crate::data::unprefixed(&name).1 {
                continue;
            }
            let value = decl.value_text();
            if value.contains('-') && value.split([' ', '(', ',']).any(|w| crate::data::unprefixed(w).1)
                || decl.dynamic(dialect)
            {
                continue;
            }
            let earlier = decls[..i].iter().enumerate().rev().find(|(_, d)| d.name() == name);
            let Some((j, first)) = earlier else { continue };
            if j + 1 == i
                || first.value_text() == value
                || first.dynamic(dialect)
                || first.important() != decl.important()
            {
                continue;
            }
            let first_value = first.value_text();
            if first_value.split([' ', '(', ',']).any(|w| crate::data::unprefixed(w).1) {
                continue;
            }
            cx.report(
                decl.node,
                format!("`{name}` is set above already, to `{first_value}`; only this one applies"),
            )
            .label(first.node, "overridden")
            .emit();
        }
    }
}
