use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, FUNCTIONS, method_name, plain_name, variable_name};

rule! {
    /// A function that calls itself with no condition anywhere in its body: every call
    /// makes another, until the stack is exhausted and the script dies. Usually the call
    /// was meant for a parent method or a function of a similar name.
    UnconditionalRecursion,
    "unconditional-recursion",
    Recommended,
    Error,
    ["bug"],
    "a function calls itself on every path",
}

/// Whether `body` decides anything: a branch, a loop, a `try`, a short-circuit or a
/// conditional operator.
fn branches(body: SyntaxNode<'_>) -> bool {
    body.descendants().any(|d| {
        matches!(
            d.kind(),
            IF_STMT
                | SWITCH_STMT
                | MATCH_EXPR
                | WHILE_STMT
                | DO_STMT
                | FOR_STMT
                | FOREACH_STMT
                | TRY_STMT
                | CONDITIONAL_EXPR
                | CLOSURE
                | ARROW_FN
                | YIELD_EXPR
                | YIELD_FROM_EXPR
                | THROW_EXPR
        ) || d.kind() == BINARY_EXPR
            && d.child_tokens()
                .next()
                .is_some_and(|t| matches!(t.kind(), AMP2 | PIPE2 | AND_KW | OR_KW | QUESTION2))
    })
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for function in cx.nodes_of(FUNCTION_DECL).chain(cx.nodes_of(METHOD_DECL)) {
        let (Some(name), Some(body)) = (function.child(NAME), function.child(BLOCK)) else { continue };
        // The name has to appear in the body for the function to call itself.
        let body_text = body.text();
        let needle = name.text();
        let (lower_first, upper_first) =
            needle.first().map_or((0, 0), |b| (b.to_ascii_lowercase(), b.to_ascii_uppercase()));
        if !body_text
            .windows(needle.len())
            .any(|w| (w[0] == lower_first || w[0] == upper_first) && w.eq_ignore_ascii_case(needle))
        {
            continue;
        }
        let lower = String::from_utf8_lossy(name.text()).to_ascii_lowercase();
        if branches(body) {
            continue;
        }
        let call = body.descendants().find(|d| {
            let calls_itself = match d.kind() {
                // `\chmod()` inside a function `chmod` of a namespace calls the global one.
                CALL_EXPR if function.kind() == FUNCTION_DECL => {
                    Call::of(*d).is_some_and(|c| c.name() == lower)
                        && !d.first_child().is_some_and(|callee| callee.text().starts_with(b"\\"))
                }
                METHOD_CALL => {
                    d.first_child().and_then(variable_name) == Some("this")
                        && method_name(*d).as_deref() == Some(lower.as_str())
                }
                STATIC_CALL => {
                    d.first_child().and_then(plain_name).is_some_and(|s| s == "self" || s == "static")
                        && method_name(*d).as_deref() == Some(lower.as_str())
                }
                _ => false,
            };
            calls_itself && d.ancestors().find(|a| FUNCTIONS.contains(&a.kind())) == Some(function)
        });
        if let Some(call) = call {
            found.push((call, crate::syntax::text(name)));
        }
    }
    for (call, name) in found {
        cx.report(call, format!("`{name}` calls itself on every path"))
            .note("nothing ends the recursion")
            .emit();
    }
}
