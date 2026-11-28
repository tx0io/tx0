use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{comments, info};

/// A comment that turns off every lint rule, as `/* eslint-disable */`, silences the
/// finding it was written for and every other one, including those that later changes
/// introduce. Naming the rules keeps the exception narrow.
///
/// Reported are `eslint-disable`, `eslint-disable-line`, `eslint-disable-next-line` and
/// `tslint:disable` comments, and their `-line` and `-next-line` forms, that name no rule.
pub(crate) struct BlanketLintDisable(RuleInfo);

impl BlanketLintDisable {
    pub(crate) fn new() -> Self {
        Self(info(
            "blanket-lint-disable",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a comment turns off every lint rule at once instead of naming one",
        ))
    }
}

impl Default for BlanketLintDisable {
    fn default() -> Self {
        Self::new()
    }
}

const DIRECTIVES: [&str; 6] = [
    "eslint-disable-next-line",
    "eslint-disable-line",
    "eslint-disable",
    "tslint:disable-next-line",
    "tslint:disable-line",
    "tslint:disable",
];

impl Rule for BlanketLintDisable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for comment in comments::all(cx) {
            let body = comments::body(comment.text);
            let Some(directive) = DIRECTIVES.iter().find(|d| body.starts_with(**d)) else { continue };
            // A description may follow `--`; what remains before it names the rules.
            let rest = body[directive.len()..].split("--").next().unwrap_or("");
            if !rest.starts_with(char::is_whitespace) && !rest.is_empty() {
                continue;
            }
            if rest.trim().is_empty() {
                let message = format!("`{directive}` turns off every rule; name the rules it is meant for");
                cx.report_span(comment.span, crate::symbol(comment.next), message).emit();
            }
        }
    }
}
