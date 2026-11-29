//! A proprietary filter or behavior of Internet Explorer: `filter: progid:...`,
//! `-ms-filter` or `behavior`. Only old Internet Explorer read them.

use tx0_css::kind::DECLARATION;
use tx0_rule::Context;

use crate::syntax::Decl;

declare!(
    LegacyIeFilter,
    "legacy-ie-filter",
    Recommended,
    ["maintainability"],
    "a declaration uses a filter or behavior of old Internet Explorer"
);

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(DECLARATION)
        .filter_map(Decl::of)
        .filter(|d| {
            let name = d.name();
            name == "-ms-filter"
                || name == "behavior"
                || (name == "filter" && d.value_text().to_ascii_lowercase().contains("progid:"))
        })
        .collect();
    for decl in found {
        cx.report(decl.node, "only old Internet Explorer reads this").emit();
    }
}
