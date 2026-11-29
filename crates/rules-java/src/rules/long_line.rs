use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::support::{info_with, limit};

/// Long lines have to be scrolled sideways or wrapped by the editor, and in a side-by-side
/// diff they are cut off.
///
/// Counted are the characters of a line, a tab as one. Lines of `import` and `package`
/// declarations and lines with a URL are left alone, since they cannot be broken well. A
/// line above the parameter `max-length`, 150 by default, is reported.
pub(crate) struct LongLine(RuleInfo);

impl LongLine {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-line",
            Tier::All,
            Level::Warning,
            &["style"],
            "a line has more characters than the limit",
            &[("max-length", ParamValue::Integer(150), "the most characters a line may have")],
        ))
    }
}

impl Default for LongLine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongLine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max-length");
        let text = cx.text();
        let tree = cx.tree();
        let mut found = Vec::new();
        let mut start = 0usize;
        for line in text.split_inclusive('\n') {
            let content = line.trim_end_matches(['\n', '\r']);
            let begin = start;
            start += line.len();
            if content.len() <= max {
                continue;
            }
            let length = content.chars().count();
            let trimmed = content.trim_start();
            if length <= max
                || trimmed.starts_with("import ")
                || trimmed.starts_with("package ")
                || content.contains("://")
            {
                continue;
            }
            let (Ok(from), Ok(to)) = (u32::try_from(begin), u32::try_from(begin + content.len())) else {
                break;
            };
            found.push((Span::new(from, to), length, from));
        }
        for (span, length, from) in found {
            let first = from
                + u32::try_from(
                    text.get(from as usize..).unwrap_or_default().len()
                        - text.get(from as usize..).unwrap_or_default().trim_start().len(),
                )
                .unwrap_or(0);
            let symbol = crate::symbol(tree.token_at_offset(first).parent());
            cx.report_span(span, symbol, format!("this line has {length} characters, more than {max}"))
                .emit();
        }
    }
}
