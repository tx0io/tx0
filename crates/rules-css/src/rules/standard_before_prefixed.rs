//! A standard property followed by its vendor-prefixed form in the same block. Where the
//! browser reads both, the prefixed one comes last and wins, with its older behavior.

use std::collections::HashMap;

use tx0_css::kind::BLOCK;
use tx0_rule::Context;

use crate::data::unprefixed;
use crate::syntax::declarations;

declare!(
    StandardBeforePrefixed,
    "standard-before-prefixed",
    Recommended,
    ["bug"],
    "a standard property comes before its vendor-prefixed form"
);

fn check(cx: &mut Context<'_>) {
    let blocks: Vec<_> = cx.nodes_of(BLOCK).collect();
    // The first declaration of each name so far in the block.
    let mut first: HashMap<String, usize> = HashMap::new();
    for block in blocks {
        first.clear();
        let decls: Vec<_> = declarations(block).collect();
        for (i, decl) in decls.iter().enumerate() {
            let name = decl.name();
            let (bare, prefixed) = unprefixed(&name);
            let standard = if prefixed { first.get(bare).map(|&j| &decls[j]) } else { None };
            if let Some(standard) = standard {
                cx.report(
                    decl.property,
                    format!("`{name}` comes after `{bare}` and overrides it where both are read"),
                )
                .label(standard.node, "the standard property")
                .emit();
            }
            first.entry(name).or_insert(i);
        }
    }
}
