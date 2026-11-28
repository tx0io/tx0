use tx0_rule::Context;

use super::report_input;
use crate::syntax::{call_args, method_calls, variable_name};

rule! {
    /// `$xpath->query("//user[name='" . $_GET['name'] . "']")`: an `XPath` expression built
    /// from what the request sent lets the sender change it, as with `' or '1'='1`, and
    /// select other nodes of the document. `DOMXPath::query` and `evaluate` on a variable
    /// named like an `XPath` object, and `SimpleXMLElement::xpath`, are checked.
    XpathFromRequest,
    "xpath-from-request",
    Default,
    Error,
    ["security", "cwe-643"],
    "an XPath expression is built from request input",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("xpath") && !cx.text().contains("XPath") {
        return;
    }
    let sinks: Vec<_> = method_calls(cx)
        .filter(|(call, name)| {
            name == "xpath"
                || matches!(name.as_str(), "query" | "evaluate")
                    && call
                        .first_child()
                        .and_then(variable_name)
                        .is_some_and(|v| v.to_ascii_lowercase().contains("xpath"))
        })
        .filter_map(|(call, _)| Some((call, call_args(call).next()?)))
        .collect();
    for (call, arg) in sinks {
        report_input(
            cx,
            call,
            arg,
            "the XPath expression",
            "pass values as variables or check them against a pattern",
        );
    }
}
