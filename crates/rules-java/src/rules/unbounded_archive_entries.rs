use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::syntax::Call;

/// A zip bomb is a small archive whose entries expand to gigabytes. Code that extracts
/// entries without looking at their sizes, or counting them, writes whatever the archive
/// claims.
///
/// Reported is `getNextEntry()` or `entries()` of a zip in a method that never calls
/// `getSize` or `getCompressedSize` and mentions no limit.
pub(crate) struct UnboundedArchiveEntries(RuleInfo);

impl UnboundedArchiveEntries {
    pub(crate) fn new() -> Self {
        Self(info(
            "unbounded-archive-entries",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-409"],
            "archive entries are read without any check of their size or count, so a small archive can expand to fill memory or disk",
        ))
    }
}

impl Default for UnboundedArchiveEntries {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnboundedArchiveEntries {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["getNextEntry", "entries"]) {
            if call.arg_count() != 0 {
                continue;
            }
            if call.named("entries")
                && !call
                    .receiver
                    .is_some_and(|r| r.text().to_ascii_lowercase().windows(3).any(|w| w == b"zip"))
            {
                continue;
            }
            let Some(method) = super::support::enclosing_code(node) else { continue };
            let checked = method
                .descendants()
                .filter_map(Call::of)
                .any(|c| c.named("getSize") || c.named("getCompressedSize"))
                || method.tokens().any(|t| {
                    let lower = t.text().to_ascii_lowercase();
                    lower.windows(5).any(|w| w == b"limit") || lower.starts_with(b"max")
                });
            if !checked {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "the entries of this archive are read without a size check").emit();
        }
    }
}
