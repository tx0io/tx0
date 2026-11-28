//! A very long stylesheet is hard to find one's way in. Lines that hold code count, and
//! the maximum is the parameter `max`, 2000 by default.

use tx0_diagnostics::Span;
use tx0_rule::Context;

declare!(
    FileLength,
    "file-length",
    Strict,
    ["maintainability"],
    "a stylesheet has more lines of code than the configured maximum",
    [("max", 2000, "the most lines with code a file may have")]
);

fn check(cx: &mut Context<'_>) {
    let max = cx.integer("max");
    let lines = cx.text().lines().filter(|l| !l.trim().is_empty()).count();
    if i64::try_from(lines).unwrap_or(i64::MAX) <= max {
        return;
    }
    let at = u32::try_from(cx.text().find(|c: char| !c.is_whitespace()).unwrap_or(0)).unwrap_or(0);
    cx.report_span(
        Span::new(at, at + 1),
        String::new(),
        format!("the stylesheet has {lines} lines of code, more than {max}"),
    )
    .note("split it into parts")
    .emit();
}
