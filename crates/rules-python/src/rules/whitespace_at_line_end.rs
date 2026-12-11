use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_python::kind::{FSTRING_MIDDLE, STRING, TSTRING_MIDDLE};
use tx0_rule::{Context, Rule};

use super::info;

/// Whitespace at the end of a line is invisible in most editors and turns up as noise in
/// diffs when someone's editor removes it. Lines inside multi-line strings are left alone,
/// since the whitespace there is part of the value. The fix removes it and is safe.
///
/// Migrations that Django wrote are left alone: their layout is Django's.
pub(crate) struct WhitespaceAtLineEnd(RuleInfo);

impl WhitespaceAtLineEnd {
    pub(crate) fn new() -> Self {
        Self(info(
            "whitespace-at-line-end",
            Tier::All,
            Level::Note,
            &["style"],
            "a line ends in spaces or tabs",
        ))
    }
}

impl Default for WhitespaceAtLineEnd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WhitespaceAtLineEnd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        let spaced =
            [" \n", "\t\n", " \r", "\t\r"].iter().any(|p| text.contains(p)) || text.ends_with([' ', '\t']);
        if !spaced {
            return;
        }
        if crate::django_migration(cx) {
            return;
        }
        let tree = cx.tree();
        let mut found = Vec::new();
        let mut offset = 0usize;
        for line in text.split_inclusive('\n') {
            let start = offset;
            offset += line.len();
            let body = line.trim_end_matches(['\n', '\r']);
            let trimmed = body.trim_end_matches([' ', '\t']);
            if trimmed.len() == body.len() {
                continue;
            }
            let (from, to) = (start + trimmed.len(), start + body.len());
            let (Ok(from), Ok(to)) = (u32::try_from(from), u32::try_from(to)) else { continue };
            let token = tree.token_at_offset(from);
            let range = token.text_range();
            let in_string = [STRING, FSTRING_MIDDLE, TSTRING_MIDDLE].contains(&token.kind())
                && range.start <= from
                && from < range.end;
            if !in_string {
                found.push(Span::new(from, to));
            }
        }
        for span in found {
            let edit = Edit { span, replacement: String::new() };
            cx.report_span(span, String::new(), "this line ends in whitespace")
                .fix(Applicability::Safe, "remove the trailing whitespace", vec![edit])
                .emit();
        }
    }
}
