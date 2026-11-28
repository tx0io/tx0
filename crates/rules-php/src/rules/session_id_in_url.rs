use tx0_rule::Context;

use super::settings::{ini_settings, off, on};

rule! {
    /// `ini_set('session.use_trans_sid', 1)` or `ini_set('session.use_only_cookies', 0)`:
    /// the session id is then also accepted from, or written into, URLs, where it leaks
    /// through logs, the `Referer` header and shared links, and where an attacker can set
    /// it for a victim.
    SessionIdInUrl,
    "session-id-in-url",
    Default,
    Error,
    ["security", "cwe-598"],
    "session ids are allowed in URLs",
}

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = ini_settings(cx)
        .into_iter()
        .filter(|(_, name, value)| {
            name == "session.use_trans_sid" && on(*value)
                || matches!(name.as_str(), "session.use_only_cookies" | "session.use_strict_mode")
                    && off(*value)
        })
        .collect();
    for (call, name, _) in found {
        cx.report(call, format!("`{name}` lets session ids travel in URLs"))
            .note("keep session ids in cookies only")
            .emit();
    }
}
