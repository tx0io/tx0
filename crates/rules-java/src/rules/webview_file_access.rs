use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{LITERAL, TRUE_KW};
use tx0_syntax::SyntaxNode;

use super::support::calls_named;
use crate::syntax::unparen;

/// A `WebView` that loads content from elsewhere runs its scripts with whatever the app
/// grants it. `setAllowFileAccess(true)` and the file URL settings let a page read the
/// app's private files, `setAllowContentAccess(true)` its content providers,
/// `setWebContentsDebuggingEnabled(true)` lets anyone with a cable inspect it, as the
/// Android `WebSettings` documentation explains (CWE-200).
///
/// Reported is one of these settings switched on.
pub(crate) struct WebviewFileAccess(RuleInfo);

impl WebviewFileAccess {
    pub(crate) fn new() -> Self {
        Self(info(
            "webview-file-access",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-200"],
            "a WebView is allowed to read local files, to run its debugger, or to expose Java objects to scripts",
        ))
    }
}

impl Default for WebviewFileAccess {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WebviewFileAccess {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(
            cx,
            &[
                "setAllowFileAccess",
                "setAllowFileAccessFromFileURLs",
                "setAllowUniversalAccessFromFileURLs",
                "setAllowContentAccess",
                "setWebContentsDebuggingEnabled",
            ],
        ) {
            if call.receiver.is_some() && call.arguments().last().is_some_and(is_true) {
                found.push((
                    node,
                    "this WebView setting exposes local data or the debugger to the pages it shows",
                ));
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
