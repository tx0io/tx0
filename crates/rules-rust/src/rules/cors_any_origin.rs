use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::syntax::*;

declare! {
    /// A CORS policy that accepts every origin lets any web site read the responses of the
    /// service from a visitor's browser (CWE-942). For a public API without credentials that
    /// is intended; for a service that relies on cookies or that is reachable only from
    /// inside a network, it exposes its data to every page the user opens. Listing the
    /// origins that may call the service limits that.
    ///
    /// Reported for the permissive presets of `tower-http`, `actix-cors` and
    /// `rocket_cors`, and for allowing any origin explicitly.
    CorsAnyOrigin, "cors-any-origin", Strict, Warning, ["security", "cwe-942"],
    "a CORS policy accepts requests from any origin"
}

impl CorsAnyOrigin {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("ors") && !cx.text_has("AllowedOrigins") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            let preset = c.path_ends_with(&["CorsLayer", "permissive"])
                || c.path_ends_with(&["CorsLayer", "very_permissive"])
                || c.path_ends_with(&["Cors", "permissive"])
                || c.path_ends_with(&["AllowOrigin", "any"])
                || c.path_ends_with(&["AllowedOrigins", "all"]);
            if preset && !in_test(cx, call) {
                let path = c.path().unwrap_or_default();
                report(cx, call, &path);
            }
        }
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(m) = MethodCall::of(call) else { continue };
            let any = match text(m.name) {
                "allow_any_origin" => m.arg_count() == 0,
                "allow_origin" => m.arguments().next().is_some_and(any_origin),
                _ => false,
            };
            if any && !in_test(cx, call) {
                let what = text(m.name).to_string();
                report_at(cx, m.name, format!("`{what}` lets every origin read the responses"))
                    .note("list the origins that may call the service")
                    .emit();
            }
        }
    }
}

fn report(cx: &mut Context<'_>, node: SyntaxNode<'_>, what: &str) {
    cx.report(node, format!("`{what}` lets every origin read the responses"))
        .note("list the origins that may call the service")
        .emit();
}

/// Whether an argument of `allow_origin` stands for every origin: `Any`, `cors::Any` or `"*"`.
fn any_origin(arg: SyntaxNode<'_>) -> bool {
    let arg = unparen(arg);
    string_literal(arg) == Some("*") || (arg.kind() == PATH_EXPR && ends_with(&path_text(arg), &["Any"]))
}
