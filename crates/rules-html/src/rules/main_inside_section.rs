//! A `main` element inside an `article`, `aside`, `footer`, `header` or `nav`. The main
//! content cannot be part of one of those; landmark navigation then finds the main region
//! inside something else.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    MainInsideSection,
    "main-inside-section",
    Recommended,
    ["bug", "accessibility"],
    "the main element is inside an article, aside, footer, header or nav"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, main) in doc.named("main") {
        let outer = doc.ancestors(index).find(|&a| {
            matches!(doc.elements[a].name.as_str(), "article" | "aside" | "footer" | "header" | "nav")
        });
        if let Some(outer) = outer {
            let name = doc.written_name(&doc.elements[outer]);
            cx.report(doc.tag(main), format!("`main` cannot be inside a `{name}`"))
                .label(doc.tag(&doc.elements[outer]), "inside this")
                .emit();
        }
    }
}
