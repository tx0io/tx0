use tx0_php::kind::{ARRAY_EXPR, LITERAL};
use tx0_rule::Context;

use crate::syntax::{call_args, method_calls, string_value};

rule! {
    /// `Request::setTrustedProxies(['0.0.0.0/0'], ...)`: every client is then trusted as a
    /// proxy, so anyone can set `X-Forwarded-For`, `-Proto` and `-Host` and choose the
    /// client address, scheme and host the application sees. Trust the addresses of your
    /// own load balancers only.
    AllProxiesTrusted,
    "all-proxies-trusted",
    Recommended,
    Warning,
    ["security", "cwe-348"],
    "every address is trusted as a proxy",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("setTrustedProxies") && !cx.text().contains("settrustedproxies") {
        return;
    }
    let mut found = Vec::new();
    for (call, name) in method_calls(cx) {
        if name != "settrustedproxies" {
            continue;
        }
        let Some(list) = call_args(call).next() else { continue };
        let everything = std::iter::once(list)
            .chain(list.descendants())
            .filter(|n| n.kind() == LITERAL || n.kind() == ARRAY_EXPR)
            .filter_map(string_value)
            .any(|s| s == "0.0.0.0/0" || s == "::/0" || s == "*");
        if everything {
            found.push(list);
        }
    }
    for list in found {
        cx.report(list, "every address is trusted as a proxy")
            .note("list the addresses of your own proxies")
            .emit();
    }
}
