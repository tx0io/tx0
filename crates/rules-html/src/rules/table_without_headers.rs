//! A table of data, with several rows of cells, that has no `th` at all. Screen readers
//! announce each cell without the header it belongs to. Tables marked as layout with
//! `role="presentation"` or `role="none"` are left alone.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    TableWithoutHeaders,
    "table-without-headers",
    Strict,
    ["accessibility"],
    "a data table has no header cells"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, table) in doc.named("table") {
        if table.templated || matches!(table.lower("role").as_deref(), Some("presentation" | "none")) {
            continue;
        }
        let inside = index + 1..table.end;
        let own = |i: &usize| doc.ancestors(*i).find(|&a| doc.elements[a].name == "table") == Some(index);
        let rows = inside.clone().filter(own).filter(|&i| doc.elements[i].name == "tr").count();
        let headers = inside.clone().filter(own).any(|i| doc.elements[i].name == "th");
        let cells = inside.filter(own).filter(|&i| doc.elements[i].name == "td").count();
        if rows >= 2 && cells >= 4 && !headers {
            at_tag(cx, &doc, table, "the table has rows of data cells but no `th` header cells");
        }
    }
}
