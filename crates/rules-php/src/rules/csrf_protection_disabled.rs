use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{literal_keyword, string_value, variable_name};

rule! {
    /// `'csrf_protection' => false` in Symfony form options, or `protected $except =
    /// ['*'];` in Laravel's CSRF middleware: forms then accept posts from any site, so a
    /// page elsewhere can make a logged-in user's browser submit them.
    CsrfProtectionDisabled,
    "csrf-protection-disabled",
    Recommended,
    Warning,
    ["security", "cwe-352"],
    "protection against cross-site request forgery is turned off",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("csrf") && !cx.text().contains("Csrf") {
        return;
    }
    let mut found = Vec::new();
    for element in cx.nodes_of(ARRAY_ELEMENT) {
        let mut parts = element.children();
        let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
        if string_value(key).is_some_and(|k| k == "csrf_protection")
            && literal_keyword(value) == Some(FALSE_KW)
        {
            found.push(element);
        }
    }
    if cx.text().contains("VerifyCsrfToken") || cx.text().contains("ValidateCsrfToken") {
        for item in cx.nodes_of(PROPERTY_ITEM) {
            if item.child(VARIABLE).and_then(variable_name) != Some("except") {
                continue;
            }
            let all = item
                .descendants()
                .filter(|d| d.kind() == LITERAL)
                .any(|l| string_value(l).is_some_and(|s| s == "*" || s == "/*"));
            if all {
                found.push(item);
            }
        }
    }
    for node in found {
        cx.report(node, "CSRF protection is turned off here")
            .note("keep it on for forms and state-changing requests")
            .emit();
    }
}
