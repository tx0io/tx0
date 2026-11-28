//! A resource loaded over plain `http://` from a stylesheet: an image, font or imported
//! stylesheet. On an HTTPS page the browser blocks or flags it; on the network it can be
//! read and replaced (CWE-319).

use tx0_rule::Context;

use super::script_url_in_css::addresses;

declare!(
    InsecureUrlInCss,
    "insecure-url-in-css",
    Recommended,
    ["security", "cwe-319"],
    "a stylesheet loads a resource over unencrypted HTTP"
);

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = addresses(cx)
        .into_iter()
        .filter(|(_, url)| {
            let lower = url.to_ascii_lowercase();
            let Some(rest) = lower.strip_prefix("http://") else { return false };
            let host = rest.split(['/', ':']).next().unwrap_or("");
            !(host == "localhost"
                || host.starts_with("127.")
                || host.rsplit('.').next() == Some("local")
                || host.contains(['$', '@', '{']))
        })
        .collect();
    for (node, _) in found {
        cx.report(node, "the resource is loaded over unencrypted HTTP").emit();
    }
}
