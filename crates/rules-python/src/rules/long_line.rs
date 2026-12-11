use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use crate::text::Lines;

use super::info_with;

/// Wide lines have to be scrolled or wrapped in editors and side-by-side diffs. Characters are
/// counted, not bytes. Lines that cannot be broken are left alone: those without a space
/// after their indentation, and those that end in a URL. So are lines with a `noqa` or
/// `type:` comment, which tools need on one line.
///
/// Migrations that Django wrote are left alone: their layout is Django's.
pub(crate) struct LongLine(RuleInfo);

impl LongLine {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-line",
            Tier::All,
            Level::Note,
            &["style"],
            "a line is wider than the configured number of characters",
            &[("max", ParamValue::Integer(120), "the most characters on a line")],
        ))
    }
}

impl Default for LongLine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongLine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let text = cx.text();
        if text.len() <= max {
            return;
        }
        if crate::django_migration(cx) {
            return;
        }
        let lines = Lines::of(cx);
        let mut found = Vec::new();
        for at in 0..lines.count() {
            let (start, end) = lines.line(text, at);
            if end - start <= max {
                continue;
            }
            let line = &text[start..end];
            let width = line.chars().count();
            let last_word = line.rsplit(' ').next().unwrap_or("");
            if width <= max
                || !line.trim_start().contains(' ')
                || last_word.contains("://")
                || line.contains("noqa")
                || line.contains("type:")
            {
                continue;
            }
            found.push((start, line.len(), width));
        }
        for (start, len, width) in found {
            let span = Span::new(
                u32::try_from(start).unwrap_or(u32::MAX),
                u32::try_from(start + len).unwrap_or(u32::MAX),
            );
            cx.report_span(
                span,
                String::new(),
                format!("this line is {width} characters wide, more than {max}"),
            )
            .emit();
        }
    }
}
