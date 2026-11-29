//! All four of `margin-top`, `-right`, `-bottom` and `-left`, or of `padding`, set in one
//! block. One shorthand says the same.

use tx0_css::kind::BLOCK;
use tx0_rule::Context;

use crate::syntax::declarations;

declare!(
    LonghandsToShorthand,
    "longhands-to-shorthand",
    Strict,
    ["style"],
    "a block sets all four sides with longhand properties"
);

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for block in cx.nodes_of(BLOCK) {
        let names: Vec<String> = declarations(block).map(|d| d.name()).collect();
        for shorthand in ["margin", "padding"] {
            let all = ["top", "right", "bottom", "left"].iter().all(|side| {
                names
                    .iter()
                    .any(|n| n.strip_prefix(shorthand).and_then(|r| r.strip_prefix('-')) == Some(side))
            });
            if all && !names.iter().any(|n| n == shorthand) {
                found.push((block, shorthand));
            }
        }
    }
    for (block, shorthand) in found {
        cx.report(block, format!("the four `{shorthand}-*` properties can be one `{shorthand}`")).emit();
    }
}
