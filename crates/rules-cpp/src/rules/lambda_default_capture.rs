use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{AMP, CAPTURE, EQ, LAMBDA_CAPTURE};
use tx0_rule::{Context, Rule};

use super::info;

/// A default capture takes whatever the body names, which makes it easy to capture a
/// reference to a local that the lambda outlives, or `this` without saying so. Listing the
/// captures states the lambda's dependencies.
pub(crate) struct LambdaDefaultCapture(RuleInfo);

impl LambdaDefaultCapture {
    pub(crate) fn new() -> Self {
        Self(info(
            "lambda-default-capture",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a lambda captures by default with `[=]` or `[&]`, which hides what it depends on",
        ))
    }
}

impl Default for LambdaDefaultCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LambdaDefaultCapture {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for capture in cx.nodes_of(CAPTURE) {
            if capture.parent().is_none_or(|p| p.kind() != LAMBDA_CAPTURE) {
                continue;
            }
            let tokens: Vec<_> = capture.child_tokens().collect();
            let default = capture.children().next().is_none()
                && tokens.len() == 1
                && (tokens[0].kind() == EQ || tokens[0].kind() == AMP);
            if !default {
                continue;
            }
            let written = String::from_utf8_lossy(tokens[0].text());
            cx.report(capture, format!("the lambda captures by default with `{written}`"))
                .note("list the captured names")
                .emit();
        }
    }
}
