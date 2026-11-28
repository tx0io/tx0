//! A form that sends its data to a plain `http://` address. Whatever the user enters,
//! passwords included, travels unencrypted (CWE-319).

use tx0_rule::Context;

use super::active_mixed_content::insecure;
use crate::doc::Doc;

declare!(
    FormPostsOverHttp,
    "form-posts-over-http",
    Recommended,
    ["security", "cwe-319"],
    "a form submits its data over unencrypted HTTP"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let name = match element.name.as_str() {
            "form" => "action",
            "button" | "input" => "formaction",
            _ => continue,
        };
        let Some(url) = element.value(name) else { continue };
        if insecure(url) {
            super::at_attr(cx, &doc, element, name, "the form data is sent over unencrypted HTTP");
        }
    }
}
