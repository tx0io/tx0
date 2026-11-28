use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `onReceivedSslError` is called when the certificate of a page does not verify. Calling
/// `handler.proceed()` there loads the page anyway, so anyone on the network can pose as the
/// server.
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
            for node in body.descendants() {
                let Some(call) = Call::of(node) else { continue };
                if call.name() == Some("proceed") && call.arg_count() == 0 {
                    cx.report(node, "certificate errors are ignored and the page loads anyway")
                        .note("call `handler.cancel()`")
                        .emit();
                }
            }
        }
    }
}
