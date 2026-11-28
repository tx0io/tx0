use tx0_rule::Context;

use super::settings::{ini_settings, on};

rule! {
    /// `ini_set('allow_url_include', 1)`: `include` and `require` then accept URLs, so
    /// any path that input reaches can make the server download and run code from
    /// another host.
    RemoteIncludeEnabled,
    "remote-include-enabled",
    Default,
    Error,
    ["security", "cwe-98"],
    "including files from URLs is turned on",
}

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = ini_settings(cx)
        .into_iter()
        .filter(|(_, name, value)| name == "allow_url_include" && on(*value))
        .collect();
    for (call, _, _) in found {
        cx.report(call, "`allow_url_include` lets `include` run code from URLs").emit();
    }
}
