use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{FSTRING_MIDDLE, STRING, TSTRING_MIDDLE};
use tx0_rule::{Context, Rule};

use super::info;

/// PEP 8 indents with four spaces. Tabs show at different widths in different editors, and
/// Python rejects code that mixes tabs and spaces in ways that make the indentation
/// ambiguous. Lines inside multi-line strings are left alone. The finding is placed on the
/// first such line of a file only.
pub(crate) struct TabIndentation(RuleInfo);

impl TabIndentation {
    pub(crate) fn new() -> Self {
        Self(info("tab-indentation", Tier::Strict, Level::Note, &["style"], "a line is indented with tabs"))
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
        if !text.starts_with('\t') && !text.contains("\n\t") {
            return;
        }
        let tree = cx.tree();
        let mut offset = 0usize;
        for line in text.split_inclusive('\n') {
            let start = offset;
            offset += line.len();
            let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
            if !line[..indent].contains('\t') || line.trim().is_empty() {
                continue;
            }
            let (Ok(from), Ok(to)) = (u32::try_from(start), u32::try_from(start + indent)) else { continue };
            let token = tree.token_at_offset(from);
            let range = token.text_range();
            if [STRING, FSTRING_MIDDLE, TSTRING_MIDDLE].contains(&token.kind()) && range.start < from {
                continue;
            }
            cx.report_span(Span::new(from, to), String::new(), "this file is indented with tabs").emit();
            return;
        }
    }
}
