//! A standard property followed by its vendor-prefixed form in the same block. Where the
//! browser reads both, the prefixed one comes last and wins, with its older behavior.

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
    for block in blocks {
        let decls: Vec<_> = declarations(block).collect();
        for (i, decl) in decls.iter().enumerate() {
            let name = decl.name();
            let (bare, prefixed) = unprefixed(&name);
            if !prefixed {
                continue;
            }
            if let Some(standard) = decls[..i].iter().find(|d| d.name() == bare) {
                cx.report(
                    decl.property,
                    format!("`{name}` comes after `{bare}` and overrides it where both are read"),
                )
                .label(standard.node, "the standard property")
                .emit();
            }
        }
    }
}
