use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{calls, literal_keyword, string_value};

rule! {
    /// `define('WP_DEBUG', true)`, `'debug' => true` in a configuration file, or
    /// `env('APP_DEBUG', true)`: debug mode shows stack traces, queries and configuration
    /// values to visitors when something fails. Turn it on per environment, from the
    /// environment, with off as the default.
    DebugModeEnabled,
    "debug-mode-enabled",
    Recommended,
    Warning,
    ["security", "cwe-489"],
    "debug mode is turned on in code or as a default",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("DEBUG") && !cx.text().contains("debug") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx) {
        match call.name() {
            "define" => {
                let name = call.arg(0).and_then(string_value);
                if name.as_deref().is_some_and(|n| {
                    matches!(n, "WP_DEBUG" | "WP_DEBUG_DISPLAY" | "SCRIPT_DEBUG" | "APP_DEBUG")
                }) && call.arg(1).and_then(literal_keyword) == Some(TRUE_KW)
                {
                    found.push(call.node);
                }
            }
            "env" | "getenv"
                if call.arg(0).and_then(string_value).as_deref() == Some("APP_DEBUG")
                    && call.arg(1).and_then(literal_keyword) == Some(TRUE_KW) =>
            {
                found.push(call.node);
            }
            _ => {}
        }
    }
    if cx.path().contains("config/") {
        for element in cx.nodes_of(ARRAY_ELEMENT) {
            let mut parts = element.children();
            let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
            let top = element
                .parent()
                .and_then(tx0_syntax::SyntaxNode::parent)
                .is_some_and(|r| r.kind() == RETURN_STMT);
            if top && string_value(key).as_deref() == Some("debug") && literal_keyword(value) == Some(TRUE_KW)
            {
                found.push(element);
            }
        }
    }
    for node in found {
        cx.report(node, "debug mode is turned on")
            .note("read it from the environment, off by default")
            .emit();
    }
}
