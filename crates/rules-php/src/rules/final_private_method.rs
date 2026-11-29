use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::has_modifier;

rule! {
    /// `final private function f()`: a private method is never overridden, so `final`
    /// says nothing, and PHP 8 warns about it when compiling. Constructors are the
    /// exception, where `final` keeps child classes from declaring their own. The fix
    /// removes `final`.
    FinalPrivateMethod,
    "final-private-method",
    Recommended,
    Warning,
    ["smell"],
    "a private method is declared `final`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("final") {
        return;
    }
    let mut found = Vec::new();
    for method in cx.nodes_of(METHOD_DECL) {
        if !has_modifier(method, FINAL_KW) || !has_modifier(method, PRIVATE_KW) {
            continue;
        }
        if method.child(NAME).is_some_and(|n| n.text().eq_ignore_ascii_case(b"__construct")) {
            continue;
        }
        let Some(modifiers) = method.child(MODIFIERS) else { continue };
        let Some(token) = modifiers.child_tokens().find(|t| t.kind() == FINAL_KW) else { continue };
        let r = token.text_range();
        // The keyword and the space after it.
        let end = token
            .next_token()
            .filter(|n| n.text_range().start > r.end)
            .map_or(r.end, |n| n.text_range().start);
        found.push((method, Span::new(r.start, end)));
    }
    for (method, span) in found {
        let name = method.child(NAME).map(crate::syntax::text).unwrap_or_default();
        cx.report(
            method.child(NAME).unwrap_or(method),
            format!("the private method `{name}` is declared `final`"),
        )
        .note("private methods are never overridden")
        .fix(Applicability::Safe, "remove `final`", vec![Edit { span, replacement: String::new() }])
        .emit();
    }
}
