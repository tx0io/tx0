use tx0_php::kind::*;
use tx0_rule::Context;

use super::settings::{ini_settings, off};
use crate::syntax::{calls, string_value, unparen};

rule! {
    /// `ini_set('session.cookie_httponly', 0)` or `session_set_cookie_params(['secure' =>
    /// false])`: without `httponly` scripts in the page can read the session cookie, so
    /// one injected script steals the session; without `secure` the cookie also travels
    /// over plain HTTP.
    SessionCookieFlagDisabled,
    "session-cookie-flag-disabled",
    Default,
    Error,
    ["security", "cwe-1004"],
    "the `httponly` or `secure` flag of the session cookie is turned off",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for (call, name, value) in ini_settings(cx) {
        if matches!(name.as_str(), "session.cookie_httponly" | "session.cookie_secure") && off(value) {
            found.push((call, name.trim_start_matches("session.cookie_").to_owned()));
        }
    }
    if cx.text().contains("session_set_cookie_params") {
        for call in calls(cx).filter(|c| c.name() == "session_set_cookie_params") {
            // The options array of PHP 7.3, or the positional form, whose fifth and sixth
            // arguments are `secure` and `httponly`.
            if let Some(options) = call.arg(0).map(unparen).filter(|a| a.kind() == ARRAY_EXPR) {
                for element in options.children() {
                    let mut parts = element.children();
                    let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
                    let key = string_value(key).map(|k| k.to_ascii_lowercase());
                    if let Some(key) = key.filter(|k| k == "secure" || k == "httponly")
                        && off(value)
                    {
                        found.push((call.node, key));
                    }
                }
            } else {
                for (index, flag) in [(3, "secure"), (4, "httponly")] {
                    if call.arg(index).is_some_and(off) {
                        found.push((call.node, flag.to_owned()));
                    }
                }
            }
        }
    }
    for (call, flag) in found {
        cx.report(call, format!("the session cookie is set without `{flag}`"))
            .note("keep `httponly` and `secure` on for the session cookie")
            .emit();
    }
}
