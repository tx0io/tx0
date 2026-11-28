use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{CAPTURE, COMPOUND_STMT, DOT3, EQ, IDENT, LAMBDA_CAPTURE, LAMBDA_EXPR};
use tx0_rule::{Context, Rule};

use super::info;

/// A capture the body does not use copies the variable or keeps a reference to it for
/// nothing, and suggests a dependency that does not exist. Captures with an initializer,
/// which may hold an object for its lifetime, are left alone.
pub(crate) struct UnusedLambdaCapture(RuleInfo);

impl UnusedLambdaCapture {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-lambda-capture",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a lambda captures a variable by name that its body never uses",
        ))
    }
}

impl Default for UnusedLambdaCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedLambdaCapture {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('[') {
            return;
        }
        for capture in cx.nodes_of(CAPTURE) {
            let Some(lambda) = capture
                .parent()
                .filter(|p| p.kind() == LAMBDA_CAPTURE)
                .and_then(tx0_syntax::SyntaxNode::parent)
            else {
                continue;
            };
            if lambda.kind() != LAMBDA_EXPR {
                continue;
            }
            let tokens: Vec<_> = capture.child_tokens().collect();
            let names: Vec<_> = tokens.iter().filter(|t| t.kind() == IDENT).collect();
            let [name] = names.as_slice() else { continue };
            if tokens.iter().any(|t| t.kind() == EQ || t.kind() == DOT3)
                || capture.children().next().is_some()
            {
                continue;
            }
            let Some(body) = lambda.child(COMPOUND_STMT) else { continue };
            let header_mentions = lambda
                .children()
                .filter(|c| c.kind() != COMPOUND_STMT && c.kind() != LAMBDA_CAPTURE)
                .any(|c| c.tokens().any(|t| t.kind() == IDENT && t.text() == name.text()));
            let used = body.tokens().any(|t| t.kind() == IDENT && t.text() == name.text());
            // A macro in the body may use the name without spelling it.
            let macro_in_body = body
                .descendants()
                .any(|d| d.kind() == tx0_cpp::kind::MACRO_ARG || d.kind() == tx0_cpp::kind::MACRO_STMT);
            if used || header_mentions || macro_in_body {
                continue;
            }
            let written = String::from_utf8_lossy(name.text());
            cx.report(capture, format!("`{written}` is captured but not used"))
                .note("remove it from the capture list")
                .emit();
        }
    }
}
