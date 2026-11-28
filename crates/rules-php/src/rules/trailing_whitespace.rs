use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::Context;

use super::layout::whitespace;

rule! {
    /// Spaces or tabs at the end of a line: invisible in the editor, they show up as
    /// changes in diffs and reviews whenever someone's editor removes them. The fix
    /// removes them. Text in strings, heredocs and inline HTML is left alone.
    TrailingWhitespace,
    "trailing-whitespace",
    Strict,
    Note,
    ["style"],
    "a line ends with spaces or tabs",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains(" \n") && !cx.text().contains("\t\n") && !cx.text().contains(" \r\n") {
        return;
    }
    let mut found = Vec::new();
    for (at, run) in whitespace(cx) {
        let mut offset = 0usize;
        for line in run.split_inclusive('\n') {
            if line.ends_with('\n') {
                let content = line.trim_end_matches(['\n', '\r']);
                if !content.is_empty() {
                    let start = at + u32::try_from(offset).unwrap_or(0);
                    found.push(Span::new(start, start + u32::try_from(content.len()).unwrap_or(0)));
                }
            }
            offset += line.len();
        }
    }
    for span in found {
        cx.report_span(span, String::new(), "this line ends with whitespace")
            .fix(Applicability::Safe, "remove it", vec![Edit { span, replacement: String::new() }])
            .emit();
    }
}
