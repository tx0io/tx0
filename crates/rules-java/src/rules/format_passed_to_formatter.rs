use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::ARG_LIST;

use super::support::calls_named;
use crate::syntax::Call;

/// `System.out.printf(String.format(...))` formats twice, and a `%` in the formatted text
/// is read as a specifier the second time. Logging calls take a pattern with placeholders
/// and format only when the message is written; formatting in advance does the work even
/// for messages that are dropped.
///
/// Reported is `String.format` as the only argument of `printf`, or of `trace`, `debug`,
/// `info`, `warn` or `error` on a receiver named like a logger.
pub(crate) struct FormatPassedToFormatter(RuleInfo);

impl FormatPassedToFormatter {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-passed-to-formatter",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a string built with `String.format` is passed to `printf` or a logging call that formats its arguments itself",
        ))
    }
}

impl Default for FormatPassedToFormatter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FormatPassedToFormatter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["format"]) {
            if call.receiver.is_none_or(|r| r.text() != b"String") {
                continue;
            }
            let Some(args) = node.parent().filter(|p| p.kind() == ARG_LIST) else { continue };
            if args.children().count() != 1 {
                continue;
            }
            let Some(outer) = args.parent().and_then(Call::of) else { continue };
            let logger = outer.receiver.is_some_and(|r| {
                let lower = r.text().to_ascii_lowercase();
                lower.windows(3).any(|w| w == b"log")
            });
            let formats = outer.named("printf")
                || (logger && ["trace", "debug", "info", "warn", "error"].iter().any(|n| outer.named(n)));
            if formats {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this text is formatted before a call that formats its arguments itself").emit();
        }
    }
}
