use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{LITERAL, TRUE_KW};
use tx0_syntax::SyntaxNode;

use super::support::calls_named;
use crate::syntax::unparen;

/// A `WebView` with JavaScript enabled runs the scripts of every page it loads, so a page
/// from an untrusted source or a response modified on the way can act inside the app
/// (CWE-79). Apps that show only their own content can leave it off, as the Android
/// security guidance advises.
///
/// Reported is `setJavaScriptEnabled(true)`.
pub(crate) struct WebviewJavascriptEnabled(RuleInfo);

impl WebviewJavascriptEnabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "webview-javascript-enabled",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-79"],
            "JavaScript is switched on for a WebView",
        ))
    }
}

impl Default for WebviewJavascriptEnabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WebviewJavascriptEnabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["setJavaScriptEnabled"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["setJavaScriptEnabled"]) {
            if call.receiver.is_some() && call.arguments().last().is_some_and(is_true) {
                found.push((node, "this WebView runs the scripts of every page it loads"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

/// Whether an expression is the literal `true` or `Boolean.TRUE`.
fn is_true(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    (expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == TRUE_KW))
        || expr.text().ends_with(b"Boolean.TRUE")
}
