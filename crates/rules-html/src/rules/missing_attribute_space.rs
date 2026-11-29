//! An attribute that follows a quoted value without a space, as in
//! `<a href="x"class="y">`. Browsers accept it but report a parse error, and it is
//! usually a sign of a quote or space lost in editing.

use tx0_html::kind::{ATTR_NAME, ATTR_VALUE, ATTRIBUTE, START_TAG};
use tx0_rule::Context;

declare!(
    MissingAttributeSpace,
    "missing-attribute-space",
    Recommended,
    ["bug"],
    "two attributes are written without a space between them"
);

fn check(cx: &mut Context<'_>) {
    if crate::doc::Doc::of(cx).templated {
        return;
    }
    let tags: Vec<_> = cx.nodes_of(START_TAG).collect();
    for tag in tags {
        let mut previous_quoted = false;
        for attr in tag.children().filter(|c| c.kind() == ATTRIBUTE) {
            let Some(name) = attr.child_token(ATTR_NAME) else { continue };
            let glued = name.leading_trivia().next().is_none();
            if previous_quoted && glued && !name.text().starts_with(b"{") && !name.text().starts_with(b"%") {
                cx.report(attr, "the attribute follows the previous value without a space").emit();
            }
            previous_quoted = attr
                .child_token(ATTR_VALUE)
                .is_some_and(|v| v.text().first().is_some_and(|q| matches!(q, b'"' | b'\'')));
        }
    }
}
