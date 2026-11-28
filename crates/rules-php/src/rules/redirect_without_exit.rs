use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, jumps, string_value};

rule! {
    /// `wp_redirect($url);` or `header('Location: /login');` as the last word of a check
    /// that the user may see a page, followed by more code: the redirect only sets a
    /// header, the script goes on, and the rest of the page is still produced and sent.
    /// `exit` right after the redirect stops it.
    RedirectWithoutExit,
    "redirect-without-exit",
    Recommended,
    Warning,
    ["security", "cwe-698"],
    "a redirect is not followed by `exit`",
}

/// Whether a statement redirects: `wp_redirect`, `wp_safe_redirect`, or a `Location`
/// header.
fn redirects(stmt: SyntaxNode<'_>) -> bool {
    let Some(call) = stmt.first_child().filter(|_| stmt.kind() == EXPR_STMT).and_then(Call::of) else {
        return false;
    };
    match call.name() {
        "wp_redirect" | "wp_safe_redirect" => true,
        "header" => call.arg(0).is_some_and(|h| {
            let mut first = h;
            while matches!(first.kind(), BINARY_EXPR | INTERPOLATED_STRING) {
                let Some(next) = first.first_child() else { break };
                first = next;
            }
            let text =
                string_value(first).unwrap_or_else(|| String::from_utf8_lossy(first.text()).into_owned());
            text.trim_start_matches(['"', '\'']).to_ascii_lowercase().starts_with("location:")
        }),
        _ => false,
    }
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("redirect") && !cx.text().contains("Location") {
        return;
    }
    let mut found = Vec::new();
    for block in cx.nodes_of(BLOCK).chain(cx.nodes_of(COLON_BLOCK)).chain(cx.nodes_of(CASE_CLAUSE)) {
        let statements: Vec<_> = block.children().collect();
        for (i, stmt) in statements.iter().enumerate() {
            if !redirects(*stmt) {
                continue;
            }
            // The next statement ends the script or the function; at the end of a branch,
            // the code after the branch runs instead, which is what this rule is about.
            match statements.get(i + 1) {
                Some(next) if jumps(*next) => {}
                Some(next)
                    if next.kind() == EXPR_STMT
                        && next
                            .first_child()
                            .and_then(Call::of)
                            .is_some_and(|c| matches!(c.name(), "wp_die" | "die")) => {}
                Some(_) => found.push(*stmt),
                None => {
                    let in_if = block
                        .parent()
                        .is_some_and(|p| matches!(p.kind(), IF_STMT | ELSEIF_CLAUSE | ELSE_CLAUSE));
                    if in_if {
                        found.push(*stmt);
                    }
                }
            }
        }
    }
    for stmt in found {
        cx.report(stmt, "the script goes on after this redirect")
            .note("call `exit` right after redirecting")
            .emit();
    }
}
