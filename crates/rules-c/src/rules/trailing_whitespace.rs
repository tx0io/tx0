use super::info;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// Spaces and tabs at the end of a line are invisible, show up in diffs as changes, and
/// after a `\` they end a line continuation that looks intact. The first such line is
/// reported, with the number of lines.
pub(crate) struct TrailingWhitespace(RuleInfo);

impl TrailingWhitespace {
    pub(crate) fn new() -> Self {
        Self(info(
            "trailing-whitespace",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "lines of a file end with spaces or tabs",
        ))
    }
}

impl Default for TrailingWhitespace {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TrailingWhitespace {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        let mut first: Option<(usize, usize)> = None;
        let mut count = 0;
        let mut offset = 0;
        for line in text.split_inclusive('\n') {
            let body = line.trim_end_matches(['\n', '\r']);
            let trimmed = body.trim_end_matches([' ', '\t']);
            if trimmed.len() < body.len() {
                count += 1;
                if first.is_none() {
                    first = Some((offset + trimmed.len(), offset + body.len()));
                }
            }
            offset += line.len();
        }
        let Some((start, end)) = first else { return };
        let span =
            tx0_diagnostics::Span::new(u32::try_from(start).unwrap_or(0), u32::try_from(end).unwrap_or(0));
        let message = if count == 1 {
            "this line ends with whitespace".to_owned()
        } else {
            format!("this line and {} more end with whitespace", count - 1)
        };
        cx.report_span(span, String::new(), message).emit();
    }
}
