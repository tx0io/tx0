//! A script or stylesheet from a public CDN without `integrity`. If the CDN or the package
//! is compromised, the page runs whatever it serves (CWE-829, CWE-353). Subresource
//! integrity makes the browser refuse a file that differs from the one tested.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    CdnWithoutIntegrity,
    "cdn-without-integrity",
    Recommended,
    ["security", "cwe-829"],
    "a script or stylesheet from a public CDN has no integrity hash"
);

/// Hosts that serve versioned copies of public packages, whose files do not change.
const CDNS: &[&str] = &[
    "cdnjs.cloudflare.com",
    "cdn.jsdelivr.net",
    "unpkg.com",
    "code.jquery.com",
    "ajax.googleapis.com",
    "stackpath.bootstrapcdn.com",
    "maxcdn.bootstrapcdn.com",
    "netdna.bootstrapcdn.com",
    "ajax.aspnetcdn.com",
    "cdn.rawgit.com",
    "rawgit.com",
    "cdn.staticfile.org",
    "lib.baomitu.com",
    "cdn.bootcdn.net",
    "cdn.bootcss.com",
    "esm.sh",
    "cdn.skypack.dev",
    "ga.jspm.io",
];

/// The host of a URL that is absolute or starts with `//`.
pub(crate) fn host(url: &str) -> Option<String> {
    let lower = url.trim().to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .or_else(|| lower.strip_prefix("//"))?;
    Some(rest.split(['/', ':', '?', '#']).next().unwrap_or("").to_owned())
}

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let name = match element.name.as_str() {
            "script" => "src",
            "link"
                if element
                    .lower("rel")
                    .is_some_and(|r| r.split_ascii_whitespace().any(|t| t == "stylesheet")) =>
            {
                "href"
            }
            _ => continue,
        };
        if element.bound("integrity") || element.templated {
            continue;
        }
        let Some(url) = element.value(name) else { continue };
        let Some(host) = host(url) else { continue };
        if CDNS.contains(&host.as_str()) {
            at_tag(cx, &doc, element, format!("the file from `{host}` is used without an `integrity` hash"));
        }
    }
}
