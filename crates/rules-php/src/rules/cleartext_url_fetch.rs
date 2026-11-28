use tx0_rule::Context;

use crate::syntax::{calls, plain_name, string_value};

rule! {
    /// `file_get_contents('http://api.example.com/rates')`: a request over plain HTTP can
    /// be read and changed by anyone on the network path, and its answer is trusted as if
    /// it came from the server. Use `https://`. Local addresses are left alone.
    CleartextUrlFetch,
    "cleartext-url-fetch",
    Recommended,
    Warning,
    ["security", "cwe-319"],
    "the server fetches a URL over plain HTTP",
}

fn plain_http(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else { return false };
    let host = rest.split(['/', ':', '?']).next().unwrap_or_default().to_ascii_lowercase();
    !(host.is_empty()
        || host == "localhost"
        || host.starts_with("127.")
        || host.starts_with("192.168.")
        || host.starts_with("10.")
        || [".local", ".test", ".localhost"]
            .iter()
            .any(|tld| host.rsplit_once('.').is_some_and(|(_, t)| format!(".{t}") == *tld))
        || host == "example.com"
        || host.ends_with(".example.com")
        || host.ends_with(".example.org")
        || host.contains('%'))
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("http://") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx) {
        let url = match call.name() {
            "file_get_contents"
            | "fopen"
            | "curl_init"
            | "wp_remote_get"
            | "wp_remote_post"
            | "wp_remote_request"
            | "wp_safe_remote_get"
            | "wp_safe_remote_post"
            | "get_headers"
            | "simplexml_load_file" => call.arg(0),
            "curl_setopt" if call.arg(1).and_then(plain_name).is_some_and(|n| n == "curlopt_url") => {
                call.arg(2)
            }
            _ => None,
        };
        if let Some(url) = url.filter(|u| string_value(*u).is_some_and(|s| plain_http(&s))) {
            found.push(url);
        }
    }
    for url in found {
        cx.report(url, "this URL is fetched over plain HTTP").note("use `https://`").emit();
    }
}
