//! An end tag that closes no open element, such as a `</div>` too many, a `</p>` after a
//! block closed the paragraph already, or an end tag of a void element such as `</br>`.
//! Browsers drop it, so the structure differs from what the indentation suggests.

use tx0_html::kind::{END_TAG, TAG_NAME};
use tx0_rule::Context;
use tx0_syntax::SyntaxKind;

use crate::doc::Doc;

declare!(StrayEndTag, "stray-end-tag", Recommended, ["bug"], "an end tag closes no open element");

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if !doc.whole || doc.templated {
        return;
    }
    let errors: Vec<_> = cx.nodes_of(SyntaxKind::ERROR).filter_map(|e| e.child(END_TAG)).collect();
    for tag in errors {
        let name = tag
            .child_token(TAG_NAME)
            .map(|t| String::from_utf8_lossy(t.text()).to_ascii_lowercase())
            .unwrap_or_default();
        let message = if tx0_html::kind::is_void(name.as_bytes()) {
            format!("`{name}` is a void element and has no end tag")
        } else {
            format!("`</{name}>` closes no open element")
        };
        cx.report(tag, message).emit();
    }
}
