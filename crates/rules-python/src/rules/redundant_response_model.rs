use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::ARROW;
use tx0_rule::{Context, Rule};
use tx0_syntax::{Element, SyntaxNode};

use crate::api::keyword;
use crate::syntax::same_tokens;
use crate::web::{Framework, routes};

use super::info;

/// `FastAPI` takes the response model from the handler's return annotation. Repeating it in
/// `response_model=` says the same twice, and the two drift apart when only one is changed.
pub(crate) struct RedundantResponseModel(RuleInfo);

impl RedundantResponseModel {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-response-model",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a FastAPI route gives `response_model` the same type as its return annotation, which FastAPI already uses",
        ))
    }
}

impl Default for RedundantResponseModel {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantResponseModel {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("response_model") {
            return;
        }
        for route in routes(cx) {
            if route.framework != Framework::FastApi {
                continue;
            }
            let Some(model) = keyword(route.call, b"response_model") else { continue };
            let annotation: Option<SyntaxNode<'_>> = route
                .def
                .elements()
                .skip_while(|e| !matches!(e, Element::Token(t) if t.kind() == ARROW))
                .find_map(Element::into_node);
            if annotation.is_some_and(|a| same_tokens(a, model)) {
                cx.report(model, "the return annotation already gives this response model").emit();
            }
        }
    }
}
