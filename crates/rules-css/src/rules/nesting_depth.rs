//! Rules nested deeper than the parameter `max`, 4 by default, in SCSS, Less or CSS
//! nesting. The compiled selectors grow with every level and follow the markup closely.

use tx0_css::kind::RULE;
use tx0_rule::Context;

declare!(
    NestingDepth,
    "nesting-depth",
    Strict,
    ["maintainability"],
    "rules are nested deeper than the configured maximum",
    [("max", 4, "the deepest nesting of rules allowed")]
);

fn check(cx: &mut Context<'_>) {
    let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
    let found: Vec<_> = cx
        .nodes_of(RULE)
        .filter(|r| r.ancestors().filter(|a| a.kind() == RULE).count() == max)
        .filter(|r| r.descendants().any(|d| d.kind() == RULE))
        .collect();
    for rule in found {
        let inner = rule.descendants().find(|d| d.kind() == RULE).expect("a nested rule");
        cx.report(inner, format!("the rule is nested more than {max} levels deep")).emit();
    }
}
