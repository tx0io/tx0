//! An `@font-face` without `font-display`. Browsers then hide text for up to three seconds
//! while the font loads.

use tx0_css::kind::{AT_RULE, BLOCK};
use tx0_rule::Context;

use crate::syntax::{at_rule_name, declarations};

declare!(
    FontFaceWithoutDisplay,
    "font-face-without-display",
    Strict,
    ["performance"],
    "an @font-face does not set font-display"
);

fn check(cx: &mut Context<'_>) {
    let rules: Vec<_> = cx.nodes_of(AT_RULE).filter(|r| at_rule_name(*r) == "font-face").collect();
    for rule in rules {
        let Some(block) = rule.child(BLOCK) else { continue };
        if !declarations(block).any(|d| d.name() == "font-display") {
            cx.report(rule, "without `font-display` text stays invisible while the font loads").emit();
        }
    }
}
