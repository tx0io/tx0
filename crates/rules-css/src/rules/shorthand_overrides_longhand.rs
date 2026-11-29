//! A shorthand property after one of its longhands in the same block, such as `padding`
//! after `padding-top`. The shorthand resets the longhand, so the longhand has no effect.

use tx0_css::kind::BLOCK;
use tx0_rule::Context;

use crate::data::SHORTHANDS;
use crate::syntax::{Decl, declarations, dialect};

declare!(
    ShorthandOverridesLonghand,
    "shorthand-overrides-longhand",
    Recommended,
    ["bug"],
    "a shorthand property resets a longhand set before it"
);

fn check(cx: &mut Context<'_>) {
    let dialect = dialect(cx);
    let blocks: Vec<_> = cx.nodes_of(BLOCK).collect();
    for block in blocks {
        let decls: Vec<_> = declarations(block).collect();
        let names: Vec<String> = decls.iter().map(Decl::name).collect();
        for (i, (decl, name)) in decls.iter().zip(&names).enumerate() {
            let Some((_, longhands)) = SHORTHANDS.iter().find(|(s, _)| s == name) else { continue };
            if decl.dynamic(dialect) {
                continue;
            }
            if let Some((longhand, long)) = decls[..i]
                .iter()
                .zip(&names)
                .find(|(d, n)| longhands.contains(&n.as_str()) && (!d.important() || decl.important()))
            {
                cx.report(decl.node, format!("`{name}` resets `{long}`, set above"))
                    .label(longhand.node, "has no effect")
                    .emit();
            }
        }
    }
}
