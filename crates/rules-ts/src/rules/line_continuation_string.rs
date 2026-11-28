use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{LITERAL, STRING};

use super::info;
use super::string_escapes::escapes;

/// A backslash at the end of a line inside a string continues the string on the next line
/// without a line break in its value. The indentation of the next line becomes part of
/// the string, and a space after the backslash turns it into a syntax error. A template
/// literal or a concatenation says what is meant.
pub(crate) struct LineContinuationString(RuleInfo);

impl LineContinuationString {
    pub(crate) fn new() -> Self {
        Self(info(
            "line-continuation-string",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a string literal continues on the next line after a backslash",
        ))
    }
}

impl Default for LineContinuationString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LineContinuationString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == STRING) else { continue };
            let Ok(text) = std::str::from_utf8(token.text()) else { continue };
            if let Some(escape) = escapes(text).into_iter().find(|e| e.next == '\n' || e.next == '\r') {
                let start = token.text_range().start + u32::try_from(escape.at).unwrap_or(0);
                cx.report_span(
                    Span::new(start, start + 1),
                    crate::symbol(literal),
                    "this string continues on the next line after a backslash",
                )
                .emit();
            }
        }
    }
}
