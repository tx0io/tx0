//! An inline script that runs a string as code: `eval`, `new Function`, or `setTimeout`
//! and `setInterval` with a string. Whatever reaches the string runs with the page's
//! rights (CWE-95), and a Content Security Policy has to allow `unsafe-eval` for it.

use tx0_diagnostics::Span;
use tx0_rule::Context;
use tx0_ts::kind::{ARG_LIST, CALL_EXPR, NAME_REF, NEW_EXPR, NO_SUBST_TEMPLATE, STRING, TEMPLATE_EXPR};

use crate::script::Scripts;

declare!(
    StringEvaluatedAsCode,
    "string-evaluated-as-code",
    Recommended,
    ["security", "cwe-95"],
    "an inline script runs a string as code"
);

fn check(cx: &mut Context<'_>) {
    let scripts = Scripts::of(cx);
    let symbol = crate::symbol(cx.tree().node(tx0_syntax::NodeId::ROOT));
    for script in &scripts.0 {
        let Some(tree) = &script.tree else { continue };
        for node in tree.root().descendants() {
            let kind = node.kind();
            if kind != CALL_EXPR && kind != NEW_EXPR {
                continue;
            }
            let Some(callee) = node.first_child().filter(|c| c.kind() == NAME_REF) else { continue };
            let name = callee.text();
            let first_arg = node.child(ARG_LIST).and_then(tx0_syntax::SyntaxNode::first_child);
            let string_arg = first_arg.is_some_and(|a| {
                a.kind() == TEMPLATE_EXPR
                    || a.first_token().is_some_and(|t| t.kind() == STRING || t.kind() == NO_SUBST_TEMPLATE)
            });
            let message = match name {
                b"eval" if kind == CALL_EXPR => "`eval` runs a string as code",
                b"Function" => "`Function` builds code from a string",
                b"setTimeout" | b"setInterval" if string_arg && kind == CALL_EXPR => {
                    "a string passed as the callback runs as code"
                }
                _ => continue,
            };
            let range = node.text_range();
            cx.report_span(
                Span::new(script.offset + range.start, script.offset + range.end),
                symbol.clone(),
                message,
            )
            .emit();
        }
    }
}
