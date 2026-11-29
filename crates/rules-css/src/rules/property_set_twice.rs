//! A property set twice in one block to different values, with other declarations
//! between them. Only the later one applies. Pairs written next to each other are left
//! alone, since that is how fallbacks for older browsers are written, and so are values
//! with vendor prefixes or variables.

use std::collections::HashMap;

use tx0_css::Dialect;
use tx0_css::kind::BLOCK;
use tx0_rule::Context;

use crate::syntax::{Decl, declarations, dialect};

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
    // The last declaration of each name so far in the block, by position.
    let mut last: HashMap<String, usize> = HashMap::new();
    for block in blocks {
        last.clear();
        let decls: Vec<_> = declarations(block).collect();
        for (i, decl) in decls.iter().enumerate() {
            let name = decl.name();
            let earlier = last.get(&name).copied();
            if let Some(j) = earlier {
                check_pair(cx, dialect, &name, (j, &decls[j]), (i, decl));
            }
            last.insert(name, i);
        }
    }
}

/// Reports `decl` if it sets the property of the earlier declaration `first` again.
fn check_pair(
    cx: &mut Context<'_>,
    dialect: Dialect,
    name: &str,
    (j, first): (usize, &Decl<'_>),
    (i, decl): (usize, &Decl<'_>),
) {
    if name.is_empty() || decl.is_variable() || crate::data::unprefixed(name).1 || j + 1 == i {
        return;
    }
    let value = decl.value_text();
    if value.contains('-') && value.split([' ', '(', ',']).any(|w| crate::data::unprefixed(w).1)
        || decl.dynamic(dialect)
    {
        return;
    }
    if first.value_text() == value || first.dynamic(dialect) || first.important() != decl.important() {
        return;
    }
    let first_value = first.value_text();
    if first_value.split([' ', '(', ',']).any(|w| crate::data::unprefixed(w).1) {
        return;
    }
    cx.report(decl.node, format!("`{name}` is set above already, to `{first_value}`; only this one applies"))
        .label(first.node, "overridden")
        .emit();
}
