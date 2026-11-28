//! A script, stylesheet, frame, plugin or form loaded over plain `http://`. On a page
//! served over HTTPS, browsers block such active content, so the page breaks; on a page
//! served over HTTP, anyone on the network can replace the script (CWE-319, CWE-829).
//! Local addresses, such as `localhost`, are left alone.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    ActiveMixedContent,
    "active-mixed-content",
    Recommended,
    ["security", "cwe-319"],
    "a script, stylesheet or frame is loaded over unencrypted HTTP"
);

/// Whether a URL is plain HTTP to a host that is not local.
pub(crate) fn insecure(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("http://") else { return false };
    let host = rest.split(['/', ':', '?', '#']).next().unwrap_or("");
    let local = host == "localhost"
        || host.starts_with("127.")
        || host == "0.0.0.0"
        || host.starts_with("192.168.")
        || host.starts_with("10.")
        || host
            .rsplit('.')
            .next()
            .is_some_and(|tld| matches!(tld, "local" | "localhost" | "test" | "example" | "invalid"))
        || ["example.com", "example.org", "example.net"]
            .iter()
            .any(|e| host == *e || host.ends_with(&format!(".{e}")))
        || host.contains(['{', '$', '<', '%']);
    !host.is_empty() && !local
}

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let name = match element.name.as_str() {
            "script" | "iframe" | "frame" | "embed" => "src",
            "object" => "data",
            "link" => {
                let rel = element.lower("rel").unwrap_or_default();
                if !rel
                    .split_ascii_whitespace()
                    .any(|r| matches!(r, "stylesheet" | "preload" | "modulepreload" | "import"))
                {
                    continue;
                }
                "href"
            }
            _ => continue,
        };
        let Some(url) = element.value(name) else { continue };
        if insecure(url) {
            let tag = doc.written_name(element);
            super::at_attr(cx, &doc, element, name, format!("the `{tag}` is loaded over unencrypted HTTP"));
        }
    }
}
