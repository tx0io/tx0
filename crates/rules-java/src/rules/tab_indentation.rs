use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Span;
use tx0_java::kind::TEXT_BLOCK;

/// A tab is as wide as each editor makes it, so code indented with tabs, or with tabs and
/// spaces mixed, lines up for one reader and not for the next.
///
/// Reported once per file, at the first line whose indentation holds a tab; a note gives the
/// number of such lines. The contents of text blocks are not indentation.
pub(crate) struct TabIndentation(RuleInfo);

impl TabIndentation {
    pub(crate) fn new() -> Self {
        Self(info(
            "tab-indentation",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "lines are indented with tab characters, which show at different widths in different editors",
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
        let text = cx.text().as_bytes();
        if !text.contains(&b'\t') {
            return;
        }
        let tree = cx.tree();
        // Only a text block can hold an indented line that is not code; without one, the
        // token of a line is needed for the first line only.
        let blocks = cx.text_has("\"\"\"");
        let mut first = None;
        let mut count = 0usize;
        let mut offset = 0usize;
        // The search for line breaks of `str`, faster than a test of each byte.
        for line in cx.text().split('\n').map(str::as_bytes) {
            let at = offset;
            offset += line.len() + 1;
            let indent = line.iter().take_while(|b| **b == b' ' || **b == b'\t').count();
            if indent == line.len() || !line[..indent].contains(&b'\t') {
                continue;
            }
            let Ok(start) = u32::try_from(at + indent) else { break };
            if !blocks && first.is_some() {
                count += 1;
                continue;
            }
            let token = tree.token_at_offset(start);
            if token.kind() == TEXT_BLOCK && token.text_range().start < start {
                continue;
            }
            count += 1;
            if first.is_none() {
                first = Some((u32::try_from(at).unwrap_or(0), start, token));
            }
        }
        let Some((line, end, token)) = first else { return };
        let symbol = crate::symbol(token.parent());
        cx.report_span(Span::new(line, end), symbol, "this line is indented with a tab character")
            .note(format!("{count} lines of the file are indented with tabs"))
            .emit();
    }
}
