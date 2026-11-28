use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::syntax::unparen;

/// In a format string, `%n` stands for the line separator of the system the program runs
/// on; `\n` is always a line feed. Output meant for the console or for files read on
/// Windows comes out with mixed line ends.
///
/// Reported is a string literal with `\n` given as the format to `String.format`,
/// `formatted`, or `printf` and `format` of `System.out` and `System.err`.
pub(crate) struct FormatNewlineEscape(RuleInfo);

impl FormatNewlineEscape {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-newline-escape",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a format string ends lines with `\\n`, where `%n` writes the line separator of the platform",
        ))
    }
}

impl Default for FormatNewlineEscape {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FormatNewlineEscape {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["format", "printf", "formatted"]) {
            let format = if call.named("formatted") {
                call.receiver.map(unparen)
            } else if (call.named("format") && call.receiver.is_some_and(|r| r.text() == b"String"))
                || call.receiver.is_some_and(|r| r.text() == b"System.out" || r.text() == b"System.err")
            {
                call.arguments().next().map(unparen)
            } else {
                None
            };
            let newline = format
                .filter(|f| f.kind() == tx0_java::kind::LITERAL)
                .and_then(tx0_syntax::SyntaxNode::first_token)
                .is_some_and(|t| {
                    t.kind() == tx0_java::kind::STRING_LITERAL && t.text().windows(2).any(|w| w == b"\\n")
                });
            if newline {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this format string uses `\\n` where `%n` writes the platform's line separator")
                .emit();
        }
    }
}
