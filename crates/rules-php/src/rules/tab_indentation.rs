use tx0_diagnostics::Span;
use tx0_rule::Context;

use super::layout::whitespace;

rule! {
    /// Lines indented with tabs, where the common PHP coding standard (PSR-12) indents with
    /// four spaces. Mixed indentation looks different in every editor. The rule reports
    /// the first tab-indented line of a file once, for teams that follow PSR-12.
    TabIndentation,
    "tab-indentation",
    Strict,
    Note,
    ["style"],
    "code is indented with tabs",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("\n\t") {
        return;
    }
    let first = whitespace(cx).into_iter().find_map(|(at, run)| {
        let index = run.find("\n\t")?;
        let start = at + u32::try_from(index + 1).ok()?;
        Some(Span::new(start, start + 1))
    });
    if let Some(span) = first {
        cx.report_span(span, String::new(), "this file indents with tabs")
            .note("indent with four spaces")
            .emit();
    }
}
