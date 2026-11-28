use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{calls, string_value, unparen};

rule! {
    /// `add_action('wp_ajax_delete_item', 'delete_item')` where `delete_item`, in the same
    /// file, never asks `current_user_can`: every logged-in user, subscribers included,
    /// can call the handler. Check the capability the action needs before acting.
    /// Handlers declared elsewhere, and methods registered as arrays, are left alone.
    AjaxHandlerWithoutCapability,
    "ajax-handler-without-capability",
    Recommended,
    Warning,
    ["security", "cwe-862"],
    "a WordPress AJAX handler does not check the user's capabilities",
}

fn checks_capability(function: SyntaxNode<'_>) -> bool {
    let text = String::from_utf8_lossy(function.text()).to_ascii_lowercase();
    ["current_user_can", "user_can", "is_super_admin", "is_admin(", "_can("].iter().any(|w| text.contains(w))
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("wp_ajax_") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx).filter(|c| c.name() == "add_action") {
        let Some(hook) = call.arg(0).and_then(string_value) else { continue };
        if !hook.starts_with("wp_ajax_") || hook.contains("nopriv") {
            continue;
        }
        let Some(handler) = call.arg(1).map(unparen) else { continue };
        let Some(name) = string_value(handler) else { continue };
        let declared = cx
            .nodes_of(FUNCTION_DECL)
            .find(|f| f.child(NAME).is_some_and(|n| n.text().eq_ignore_ascii_case(name.as_bytes())));
        if let Some(function) = declared
            && !checks_capability(function)
        {
            found.push((handler, name));
        }
    }
    for (handler, name) in found {
        cx.report(handler, format!("the handler `{name}` never checks the user's capabilities"))
            .note("call `current_user_can` with the capability the action needs")
            .emit();
    }
}
