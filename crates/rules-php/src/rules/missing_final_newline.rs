use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::Context;

rule! {
    /// A file whose last line does not end with a line break: tools that read line by line
    /// miss or merge the last line, and every append shows the previous last line as
    /// changed. The fix adds the line break.
    MissingFinalNewline,
    "missing-final-newline",
    Strict,
    Note,
    ["style"],
    "the file does not end with a line break",
}

fn check(cx: &mut Context<'_>) {
    let text = cx.text();
    if text.is_empty() || text.ends_with('\n') {
        return;
    }
    let end = u32::try_from(text.len()).unwrap_or(u32::MAX);
    let start = text.trim_end().rfind('\n').map_or(0, |i| u32::try_from(i + 1).unwrap_or(0));
    let span = Span::new(start, end);
    cx.report_span(span, String::new(), "the file does not end with a line break")
        .fix(
            Applicability::Safe,
            "add a line break",
            vec![Edit { span: Span::new(end, end), replacement: "\n".to_owned() }],
        )
        .emit();
}
