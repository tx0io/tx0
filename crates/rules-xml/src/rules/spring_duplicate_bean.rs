//! Two beans with the same `id` in one Spring configuration file. Spring fails to start or
//! the second silently replaces the first.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    SpringDuplicateBean,
    "spring-duplicate-bean",
    Default,
    ["bug"],
    "two Spring beans in one file have the same id"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.root().is_none_or(|r| r.local() != "beans") {
        return;
    }
    let mut seen: Vec<(String, usize)> = Vec::new();
    let mut found = Vec::new();
    for (index, bean) in doc.named("bean") {
        if bean.parent.is_none_or(|p| doc.elements[p].local() != "beans" || doc.elements[p].parent.is_some())
        {
            continue;
        }
        let Some(id) = bean.value("id") else { continue };
        if let Some(&(_, first)) = seen.iter().find(|(i, _)| i == id) {
            found.push((index, first, id.to_owned()));
        } else {
            seen.push((id.to_owned(), index));
        }
    }
    for (index, first, id) in found {
        cx.report(
            doc.tag(&doc.elements[index]),
            format!("a bean with the id `{id}` is defined above already"),
        )
        .label(doc.tag(&doc.elements[first]), "first defined here")
        .emit();
    }
}
