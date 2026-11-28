//! An end tag with attributes, such as `</div class="x">`. Browsers ignore them; they are
//! usually a start tag typed as an end tag.

use tx0_html::kind::{ATTRIBUTE, END_TAG};
use tx0_rule::Context;

declare!(EndTagWithAttributes, "end-tag-with-attributes", Recommended, ["bug"], "an end tag has attributes");

fn check(cx: &mut Context<'_>) {
    let tags: Vec<_> = cx.nodes_of(END_TAG).filter(|t| t.children().any(|c| c.kind() == ATTRIBUTE)).collect();
    for tag in tags {
        if tag.text().windows(2).any(|w| w == b"{{" || w == b"{%" || w == b"<%") {
            continue;
        }
        cx.report(tag, "end tags take no attributes; the browser ignores them").emit();
    }
}
