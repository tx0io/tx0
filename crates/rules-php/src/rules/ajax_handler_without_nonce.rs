use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{calls, string_value, unparen};

rule! {
    /// `add_action('wp_ajax_save_settings', 'save_settings')` where `save_settings`, in the
    /// same file, never checks a nonce: any page the user visits can make their browser
    /// post to the handler, which then acts with the user's rights. Call
    /// `check_ajax_referer` or `wp_verify_nonce` first. Handlers declared elsewhere, and
    /// methods registered as arrays, are left alone.
    AjaxHandlerWithoutNonce,
    "ajax-handler-without-nonce",
    Recommended,
    Warning,
    ["security", "cwe-352"],
    "a WordPress AJAX or admin-post handler does not check a nonce",
}

const CHECKS: [&str; 4] = ["check_ajax_referer", "wp_verify_nonce", "check_admin_referer", "verify_nonce"];

fn checks_nonce(function: SyntaxNode<'_>) -> bool {
    String::from_utf8_lossy(function.text())
        .to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|w| CHECKS.iter().any(|c| w.contains(c)))
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("wp_ajax_") && !cx.text().contains("admin_post_") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx).filter(|c| c.name() == "add_action") {
        let Some(hook) = call.arg(0).and_then(string_value) else { continue };
        // `wp_ajax_nopriv_` handlers serve visitors who are not logged in, with nothing to forge.
        if !(hook.starts_with("wp_ajax_") || hook.starts_with("admin_post_")) || hook.contains("nopriv") {
            continue;
        }
        let Some(handler) = call.arg(1).map(unparen) else { continue };
        let Some(name) = string_value(handler) else { continue };
        let declared = cx
            .nodes_of(FUNCTION_DECL)
            .find(|f| f.child(NAME).is_some_and(|n| n.text().eq_ignore_ascii_case(name.as_bytes())));
        if let Some(function) = declared
            && !checks_nonce(function)
        {
            found.push((handler, name));
        }
    }
    for (handler, name) in found {
        cx.report(handler, format!("the handler `{name}` never checks a nonce"))
            .note("call `check_ajax_referer` or `wp_verify_nonce` before acting")
            .emit();
    }
}
