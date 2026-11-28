use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Tabs are shown with different widths by different editors and tools, so code indented
/// with them, or with a mix of tabs and spaces, lines up differently for each reader.
/// This is a convention, which is why the rule is only in the `all` tier.
///
/// Reported is the first line of code of a file whose indentation contains a tab, with the
/// number of such lines; comment lines are left alone.
pub(crate) struct TabIndentation(RuleInfo);

impl TabIndentation {
    pub(crate) fn new() -> Self {
        Self(info(
            "tab-indentation",
            Tier::All,
            Level::Note,
            &["style"],
            "a line is indented with tab characters",
        ))
    }
}

impl Default for TabIndentation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TabIndentation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains('\t') {
            return;
        }
        let mut offset = 0usize;
        let mut first = None;
        let mut count = 0;
        for line in text.split_inclusive('\n') {
            let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
            let code = line.trim();
            let comment = code.starts_with("//") || code.starts_with("/*") || code.starts_with('*');
            if line[..indent].contains('\t') && !code.is_empty() && !comment {
                count += 1;
                first.get_or_insert((offset, offset + indent));
            }
            offset += line.len();
        }
        let Some((start, end)) = first else { return };
        let (Ok(start), Ok(end)) = (u32::try_from(start), u32::try_from(end)) else { return };
        let message = if count == 1 {
            "this line is indented with tabs".to_owned()
        } else {
            format!("this line and {} more are indented with tabs", count - 1)
        };
        cx.report_span(tx0_diagnostics::Span::new(start, end), String::new(), message).emit();
    }
}
