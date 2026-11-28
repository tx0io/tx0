//! A `th` with a `scope` other than `row`, `col`, `rowgroup` or `colgroup`. Browsers then
//! guess which cells the header belongs to.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    InvalidHeaderScope,
    "invalid-header-scope",
    Default,
    ["bug", "accessibility"],
    "a table header has a scope value that does not exist"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, th) in doc.named("th") {
        if th.unknown("scope") {
            continue;
        }
        let Some(scope) = th.lower("scope") else { continue };
        if !matches!(scope.as_str(), "row" | "col" | "rowgroup" | "colgroup" | "") {
            at_attr(
                cx,
                &doc,
                th,
                "scope",
                format!("`scope=\"{scope}\"` is not one of `row`, `col`, `rowgroup` and `colgroup`"),
            );
        }
    }
}
