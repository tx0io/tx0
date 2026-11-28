use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{calls_named, is_string_literal, operation, unparen};

use super::info;

/// An `XPath` expression assembled from input lets the input change the query: a name such as
/// `' or '1'='1` selects every node. Precompiled expressions with variables, or strict
/// validation of the inserted value, keep data and query apart. The rule reports
/// `SelectNodes`, `SelectSingleNode`, `Evaluate`, `Select` on navigators and
/// `XPathExpression.Compile` whose query is a `+` with a non-literal operand or an
/// interpolated string with holes.
pub(crate) struct XpathFromStrings(RuleInfo);

impl XpathFromStrings {
    pub(crate) fn new() -> Self {
        Self(info(
            "xpath-from-strings",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-643"],
            "an XPath query is built by concatenating or interpolating values",
        ))
    }
}

impl Default for XpathFromStrings {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for XpathFromStrings {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(
            cx,
            &[
                "SelectNodes",
                "SelectSingleNode",
                "Compile",
                "Evaluate",
                "XPathSelectElements",
                "XPathSelectElement",
                "XPathEvaluate",
            ],
        ) {
            if call.named("Compile") && !call.receiver_is(&["XPathExpression"]) {
                continue;
            }
            if call.named("Evaluate")
                && !call
                    .receiver
                    .is_some_and(|r| r.text().to_ascii_lowercase().windows(3).any(|w| w == b"nav"))
            {
                continue;
            }
            let Some(query) = call.arguments().next() else { continue };
            if built(query) {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(query, format!("the XPath query of `{name}` is built from values"))
                    .note("use XPath variables or validate the value")
                    .emit();
            }
        }
    }
}

/// Whether an expression concatenates or interpolates a value that is not a literal.
pub(crate) fn built(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == tx0_csharp::kind::INTERPOLATED_STRING {
        return expr.children().any(|c| c.kind() == tx0_csharp::kind::INTERPOLATION);
    }
    operation(expr).is_some_and(|op| {
        op.operator == "+"
            && (!is_string_literal(unparen(op.left)) || !is_string_literal(unparen(op.right)))
            && (is_string_literal(unparen(op.left))
                || is_string_literal(unparen(op.right))
                || built(op.left)
                || built(op.right))
    })
}
