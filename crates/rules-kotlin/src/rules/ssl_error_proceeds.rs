use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `onReceivedSslError` is called when the certificate of a page does not verify. Calling
/// `handler.proceed()` there loads the page anyway, so anyone on the network can pose as the
/// server.
///
/// A `proceed()` inside a lambda, listener or local function, where the same body also calls
/// `cancel()` on the same handler, is the answer to a question put to the user (a dialog with
/// a trust and a cancel button), so it is not reported.
pub(crate) struct SslErrorProceeds(RuleInfo);

impl SslErrorProceeds {
    pub(crate) fn new() -> Self {
        Self(info(
            "webview-ignores-certificate-errors",
            Tier::Default,
            Level::Error,
            &["security", "android", "cwe-295"],
            "a `WebViewClient` answers certificate errors by proceeding, which turns off TLS checking for the web view",
        ))
    }
}

impl Default for SslErrorProceeds {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SslErrorProceeds {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if name_of(decl) != Some("onReceivedSslError") {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            let calls: Vec<Call<'_>> = body.descendants().filter_map(Call::of).collect();
            let cancelled: Vec<Option<&str>> = calls
                .iter()
                .filter(|c| c.name() == Some("cancel") && c.arg_count() == 0)
                .map(|c| c.receiver().map(text))
                .collect();
            for call in &calls {
                let node = call.node;
                if call.name() == Some("proceed")
                    && call.arg_count() == 0
                    && !(deferred(node, body) && cancelled.contains(&call.receiver().map(text)))
                {
                    cx.report(node, "certificate errors are ignored and the page loads anyway")
                        .note("call `handler.cancel()`")
                        .emit();
                }
            }
        }
    }
}

/// Whether `node` runs later than `body`: inside a lambda, object, anonymous or local function
/// that is part of it.
fn deferred(node: SyntaxNode<'_>, body: SyntaxNode<'_>) -> bool {
    node.ancestors()
        .take_while(|a| a.id() != body.id())
        .any(|a| matches!(a.kind(), LAMBDA_EXPR | OBJECT_LITERAL | ANON_FUN | FUN_DECL))
}
