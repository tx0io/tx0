use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARG, PARAM, PARAM_LIST};
use tx0_rule::{Context, Rule};

use crate::syntax::enclosing_body;
use crate::types::{type_child, type_text};

use super::info;

/// When a method accepts a token and then calls on with `CancellationToken.None`, the work it
/// starts can no longer be cancelled by the caller who asked for it. Passing the received
/// token on keeps cancellation working along the chain.
pub(crate) struct TokenNoneDespiteParameter(RuleInfo);

impl TokenNoneDespiteParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "token-none-despite-parameter",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a method that receives a `CancellationToken` passes `CancellationToken.None` or `default` on to another call",
        ))
    }
}

impl Default for TokenNoneDespiteParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TokenNoneDespiteParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["CancellationToken.None"]) {
            return;
        }
        for arg in cx.nodes_of(ARG) {
            let Some(value) = arg.first_child() else { continue };
            if value.text() != b"CancellationToken.None" {
                continue;
            }
            let mut body = enclosing_body(arg);
            while let Some(b) = body.filter(|b| b.child(PARAM_LIST).is_none()) {
                body = enclosing_body(b);
            }
            let Some(body) = body else { continue };
            let has_token = body
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
                .any(|p| type_child(p).map(type_text).as_deref() == Some("CancellationToken"));
            if has_token {
                cx.report(value, "`CancellationToken.None` is passed although the method received a token")
                    .emit();
            }
        }
    }
}
