use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{literal_keyword, method_name, plain_name};

rule! {
    /// `password_verify($input, $hash);` or `wp_verify_nonce($nonce, 'save');` as a
    /// statement: these functions only answer a question, so calling one without using
    /// the answer checks nothing, and the code after it runs whether the password, nonce
    /// or permission was right or not. `check_ajax_referer` counts when its third
    /// argument turns off the built-in stop.
    CheckResultIgnored,
    "check-result-ignored",
    Default,
    Error,
    ["bug", "security", "cwe-252"],
    "the result of a check function is not used",
}

const CHECKS: [&str; 18] = [
    "password_verify",
    "hash_equals",
    "wp_verify_nonce",
    "current_user_can",
    "user_can",
    "is_user_logged_in",
    "is_numeric",
    "is_int",
    "is_string",
    "is_array",
    "in_array",
    "array_key_exists",
    "file_exists",
    "is_file",
    "is_dir",
    "method_exists",
    "function_exists",
    "filter_var",
];

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for stmt in cx.nodes_of(EXPR_STMT) {
        let Some(expr) = stmt.first_child() else { continue };
        let name = match expr.kind() {
            CALL_EXPR => crate::syntax::Call::of(expr)
                .filter(|c| CHECKS.contains(&c.name()) || c.name() == "check_ajax_referer")
                .map(|c| c.name().to_owned()),
            STATIC_CALL => method_name(expr).filter(|n| {
                n == "check" && expr.first_child().and_then(plain_name).is_some_and(|c| c == "hash")
            }),
            _ => None,
        };
        let Some(name) = name else { continue };
        let args: Vec<_> =
            expr.child(ARG_LIST).into_iter().flat_map(tx0_syntax::SyntaxNode::children).collect();
        let ignored = CHECKS.contains(&name.as_str())
            || name == "hash::check"
            || name == "check"
            || name == "check_ajax_referer"
                && args.get(2).is_some_and(|a| literal_keyword(*a) == Some(FALSE_KW));
        if ignored {
            found.push((expr, name));
        }
    }
    for (expr, name) in found {
        cx.report(expr, format!("the result of `{name}` is not used"))
            .note("the call only answers a question; use the answer in a condition")
            .emit();
    }
}
