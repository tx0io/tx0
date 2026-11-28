use tx0_rule::Context;

use super::report_input;
use crate::syntax::calls;

rule! {
    /// `update_option($_POST['name'], $_POST['value'])`: when the request names the
    /// option or meta key to write, the sender can change any setting, such as the
    /// default role of new users or the site address. `update_option`, `add_option`,
    /// `delete_option`, the site option functions and the user, post and term meta
    /// functions are checked; allow only known keys.
    OptionNameFromRequest,
    "option-name-from-request",
    Recommended,
    Warning,
    ["security", "cwe-15"],
    "the name of a setting to change is taken from request input",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("_option") && !cx.text().contains("_meta") {
        return;
    }
    let mut sinks = Vec::new();
    for call in calls(cx) {
        let key = match call.name() {
            "update_option" | "add_option" | "delete_option" | "update_site_option"
            | "delete_site_option" => call.arg(0),
            "update_user_meta" | "add_user_meta" | "update_post_meta" | "add_post_meta"
            | "update_term_meta" => call.arg(1),
            _ => None,
        };
        sinks.extend(key.map(|k| (call.node, k)));
    }
    for (call, key) in sinks {
        report_input(cx, call, key, "the name of the setting", "allow only known option and meta keys");
    }
}
