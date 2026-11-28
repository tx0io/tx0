use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{AT, PREFIX_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::one_line;

/// `@file_get_contents($url)`: the `@` operator hides every warning and notice of the
/// expression, including the ones that explain a failure, and makes the failure surface
/// later and elsewhere. Check the result and handle the error instead.
pub(crate) struct ErrorSuppression(RuleInfo);

impl ErrorSuppression {
    pub(crate) fn new() -> Self {
        Self(info(
            "error-suppression",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "errors of an expression are silenced with `@`",
        ))
    }
}

impl Rule for ErrorSuppression {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> =
            cx.nodes_of(PREFIX_EXPR).filter(|e| e.first_token().is_some_and(|t| t.kind() == AT)).collect();
        for node in found {
            let text = node.first_child().map(|c| one_line(cx, c)).unwrap_or_default();
            cx.report(node, format!("the errors of `{text}` are silenced"))
                .note("check the result and handle the failure instead of hiding its warnings")
                .emit();
        }
    }
}
