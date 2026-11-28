use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARG_LIST, CAST_EXPR, OBJECT_CREATION};
use tx0_rule::{Context, Rule};

use crate::syntax::{calls_named, is_string_literal, unparen};
use crate::types::{type_child, type_text};

use super::info;

/// `Html.Raw(x)`, `new HtmlString(x)` and `(MarkupString)x` tell Razor and Blazor that `x`
/// is safe markup and must not be encoded. If `x` contains anything that came from a user,
/// its script runs in the page. The rule reports these where the value is not a literal.
pub(crate) struct RawHtmlFromValue(RuleInfo);

impl RawHtmlFromValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "raw-html-from-value",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-79"],
            "a value is written out as raw HTML with `Html.Raw`, `HtmlString` or `MarkupString`, without encoding",
        ))
    }
}

impl Default for RawHtmlFromValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RawHtmlFromValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Raw"]) {
            if !call.receiver.is_some_and(|r| r.text().ends_with(b"Html")) {
                continue;
            }
            if call.arguments().next().is_some_and(|a| !is_string_literal(unparen(a))) {
                cx.report(call.node, "a value is written as raw HTML without encoding").emit();
            }
        }
        for new in cx.nodes_of(OBJECT_CREATION) {
            if !type_child(new)
                .map(type_text)
                .is_some_and(|t| t == "HtmlString" || t == "Microsoft.AspNetCore.Html.HtmlString")
            {
                continue;
            }
            let value = new
                .child(ARG_LIST)
                .and_then(|a| a.children().next())
                .and_then(tx0_syntax::SyntaxNode::first_child);
            if value.is_some_and(|v| !is_string_literal(unparen(v))) {
                cx.report(new, "a value is written as raw HTML without encoding").emit();
            }
        }
        for cast in cx.nodes_of(CAST_EXPR) {
            if type_child(cast).map(type_text).as_deref() == Some("MarkupString")
                && cast.children().last().is_some_and(|v| !is_string_literal(unparen(v)))
            {
                cx.report(cast, "a value is written as raw HTML without encoding").emit();
            }
        }
    }
}
