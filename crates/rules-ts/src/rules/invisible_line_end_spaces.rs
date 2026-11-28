use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{NO_SUBST_TEMPLATE, TEMPLATE_HEAD, TEMPLATE_MIDDLE};

use super::info;

/// Whitespace at the end of lines is invisible in most editors but shows up as changes in
/// diffs when an editor removes it, which hides the real changes of a commit.
///
/// Reported are lines of code that end with a space or tab, except inside template
/// literals, where the whitespace is part of the string.
pub(crate) struct InvisibleLineEndSpaces(RuleInfo);

impl InvisibleLineEndSpaces {
    pub(crate) fn new() -> Self {
        Self(info(
            "invisible-line-end-spaces",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a line ends with spaces or tabs",
        ))
    }
}

impl Default for InvisibleLineEndSpaces {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InvisibleLineEndSpaces {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains(" \n") && !text.contains("\t\n") && !text.contains(" \r\n") {
            return;
        }
        let mut templates: Option<Vec<(u32, u32)>> = None;
        let mut offset = 0usize;
        for line in text.split_inclusive('\n') {
            let content = line.trim_end_matches(['\n', '\r']);
            let trimmed = content.trim_end_matches([' ', '\t']);
            if trimmed.len() < content.len() && !trimmed.is_empty() {
                let (Ok(start), Ok(end)) =
                    (u32::try_from(offset + trimmed.len()), u32::try_from(offset + content.len()))
                else {
                    break;
                };
                let templates = templates.get_or_insert_with(|| {
                    cx.tree()
                        .root()
                        .tokens()
                        .filter(|t| {
                            [NO_SUBST_TEMPLATE, TEMPLATE_HEAD, TEMPLATE_MIDDLE, tx0_ts::kind::TEMPLATE_TAIL]
                                .contains(&t.kind())
                        })
                        .map(|t| (t.text_range().start, t.text_range().end))
                        .collect()
                });
                if !templates.iter().any(|(s, e)| *s <= start && end <= *e) {
                    cx.report_span(
                        tx0_diagnostics::Span::new(start, end),
                        String::new(),
                        "this line ends with whitespace",
                    )
                    .emit();
                }
            }
            offset += line.len();
        }
    }
}
