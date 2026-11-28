use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, NAME, OVERRIDE_KW, PARAM, PARAM_LIST};
use tx0_rule::{Context, Rule};

use crate::syntax::{body, has_modifier, mentions, statements};
use crate::types::{type_child, type_text};

use super::info;

/// A caller that passes a token expects the work to stop when it is cancelled. A method that
/// accepts the token and neither checks it nor hands it on ignores the request. Overrides,
/// abstract and interface members, and methods with an empty body are left alone, since
/// their signature is often given by someone else.
pub(crate) struct UnusedCancellationToken(RuleInfo);

impl UnusedCancellationToken {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-cancellation-token",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a method takes a `CancellationToken` and never uses it, so cancelling has no effect",
        ))
    }
}

impl Default for UnusedCancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedCancellationToken {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["CancellationToken"]) {
            return;
        }
        for decl in cx.nodes_of(METHOD_DECL) {
            if has_modifier(decl, OVERRIDE_KW) {
                continue;
            }
            let Some(code) = body(decl) else { continue };
            if code.kind() == tx0_csharp::kind::BLOCK && statements(code).next().is_none() {
                continue;
            }
            let params = decl
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM);
            for param in params {
                if type_child(param).map(type_text).as_deref() != Some("CancellationToken") {
                    continue;
                }
                let Some(name) = param.child(NAME) else { continue };
                if !mentions(code, name.text()) {
                    let shown = String::from_utf8_lossy(name.text()).into_owned();
                    cx.report(name, format!("the token `{shown}` is never used")).emit();
                }
            }
        }
    }
}
