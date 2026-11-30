use tx0_php::kind::TRUE_KW;
use tx0_rule::Context;

use super::wordpress_config::defines;
use crate::syntax::literal_keyword;

rule! {
    /// `define('ALLOW_UNFILTERED_UPLOADS', true)` lets every user with the
    /// `unfiltered_upload` capability upload files of any type, including `.php`, `.html`
    /// and `.svg` files that the server or the browser then runs. Allow the extra types
    /// one by one with the `upload_mimes` filter instead.
    WpUnfilteredUploads,
    "wp-unfiltered-uploads",
    Recommended,
    Warning,
    ["security", "cwe-434"],
    "WordPress is told to accept uploads of every file type",
}

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = defines(cx)
        .into_iter()
        .filter(|d| {
            d.name == "ALLOW_UNFILTERED_UPLOADS" && d.value().and_then(literal_keyword) == Some(TRUE_KW)
        })
        .map(|d| d.call.node)
        .collect();
    for node in found {
        cx.report(node, "uploads of any file type, scripts included, are allowed").emit();
    }
}
