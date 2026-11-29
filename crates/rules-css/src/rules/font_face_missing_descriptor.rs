//! An `@font-face` without `font-family` or without `src`. Without both, the font cannot
//! be used and the rule is ignored.

use tx0_css::kind::{AT_RULE, BLOCK};
use tx0_rule::Context;

use crate::syntax::{at_rule_name, declarations};

declare!(
    FontFaceMissingDescriptor,
    "font-face-missing-descriptor",
    Default,
    ["bug"],
    "an @font-face lacks font-family or src"
);

fn check(cx: &mut Context<'_>) {
    let rules: Vec<_> = cx.nodes_of(AT_RULE).filter(|r| at_rule_name(*r) == "font-face").collect();
    for rule in rules {
        let Some(block) = rule.child(BLOCK) else { continue };
        let names: Vec<String> = declarations(block).map(|d| d.name()).collect();
        if block.children().any(|c| c.kind() != tx0_css::kind::DECLARATION)
            || names.iter().any(String::is_empty)
        {
            continue;
        }
        for needed in ["font-family", "src"] {
            if !names.iter().any(|n| n == needed) {
                cx.report(rule, format!("the `@font-face` has no `{needed}` and is ignored")).emit();
            }
        }
    }
}
