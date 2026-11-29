use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, NAME, PARAM, PARAM_LIST};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_attribute, name_text};

use super::info;

/// HTTP gives a body no meaning on GET; proxies and clients may drop it, and browsers cannot
/// send one. A `[FromBody]` parameter on a `[HttpGet]` action therefore arrives empty for
/// many callers. Query parameters, or a POST, carry the data.
pub(crate) struct BodyOnGetAction(RuleInfo);

impl BodyOnGetAction {
    pub(crate) fn new() -> Self {
        Self(info(
            "body-on-get-action",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a GET action reads a parameter from the request body, which GET requests do not reliably carry",
        ))
    }
}

impl Default for BodyOnGetAction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BodyOnGetAction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["HttpGet"]) {
            return;
        }
        for method in cx.nodes_of(METHOD_DECL) {
            if !has_attribute(method, "HttpGet") {
                continue;
            }
            let params = method
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM);
            for param in params {
                if has_attribute(param, "FromBody") {
                    let name = name_text(param);
                    cx.report(
                        param.child(NAME).unwrap_or(param),
                        format!("the GET action reads `{name}` from the body"),
                    )
                    .emit();
                }
            }
        }
    }
}
