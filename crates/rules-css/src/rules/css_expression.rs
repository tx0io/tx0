//! `expression()` in a value. Old Internet Explorer ran the JavaScript inside on every
//! layout; anything that reaches it runs in the page (CWE-79).

use tx0_css::kind::FUNCTION;
use tx0_rule::Context;

use crate::syntax::function_name;

declare!(
    CssExpression,
    "css-expression",
    Default,
    ["security", "cwe-79"],
    "a value runs script through expression()"
);

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx.nodes_of(FUNCTION).filter(|f| function_name(*f) == "expression").collect();
    for function in found {
        cx.report(function, "`expression()` runs script in old Internet Explorer").emit();
    }
}
