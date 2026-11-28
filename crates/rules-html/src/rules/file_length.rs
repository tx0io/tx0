//! A very long HTML file is hard to find one's way in. Lines that hold markup count, and
//! the maximum is the parameter `max`, 2000 by default.

use tx0_diagnostics::Span;
use tx0_rule::Context;

declare!(
    FileLength,
    "file-length",
    Strict,
    ["maintainability"],
    "a file has more lines of markup than the configured maximum",
    [("max", 2000, "the most lines with markup a file may have")]
);

fn check(cx: &mut Context<'_>) {
    let max = cx.integer("max");
    let lines = cx.text().lines().filter(|l| !l.trim().is_empty()).count();
    if i64::try_from(lines).unwrap_or(i64::MAX) <= max {
        return;
    }
    let first = cx.text().find(|c: char| !c.is_whitespace()).unwrap_or(0);
    let at = u32::try_from(first).unwrap_or(0);
    cx.report_span(
        Span::new(at, at + 1),
        String::new(),
        format!("the file has {lines} lines of markup, more than {max}"),
    )
    .note("split it into parts or templates")
    .emit();
}
