use tx0_config::{RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info_with;

/// A line longer than the parameter `max` characters, 120 by default, has to be scrolled
/// or wrapped to be read, and side-by-side diffs cut it. Characters are counted, not
/// bytes, and a tab counts as one; lines that are only a string literal or a comment with
/// a link are counted like any other. A file is reported once, at its first long line,
/// with the number of long lines it has, so that a generated table does not bury other
/// findings.
pub(crate) struct LineLength(RuleInfo);

impl LineLength {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "line-length",
            Tier::Strict,
            &["style"],
            "a line is longer than the configured number of characters",
            &[("max", 120, "the most characters a line may have")],
        ))
    }
}

impl Default for LineLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LineLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let text = cx.text();
        let tree = cx.tree();
        let mut start = 0usize;
        let mut first: Option<(Span, usize)> = None;
        let mut count = 0usize;
        for line in text.split_inclusive('\n') {
            let content = line.trim_end_matches(['\n', '\r']);
            // Only lines with more bytes than the limit can have more characters.
            if content.len() > max {
                let length = content.chars().count();
                if length > max {
                    count += 1;
                    if first.is_none() {
                        let begin = u32::try_from(start).unwrap_or(u32::MAX);
                        let end = u32::try_from(start + content.len()).unwrap_or(u32::MAX);
                        first = Some((Span::new(begin, end), length));
                    }
                }
            }
            start += line.len();
        }
        let Some((span, length)) = first else { return };
        let symbol = symbol_at(tree, span.start);
        let more = match count {
            1 => String::new(),
            2 => "; 1 more line is too long".to_owned(),
            n => format!("; {} more lines are too long", n - 1),
        };
        cx.report_span(span, symbol, format!("this line has {length} characters, more than {max}{more}"))
            .emit();
    }
}

/// The symbol of the node of the first token at or after an offset, found by a binary
/// search over the tokens.
fn symbol_at(tree: &tx0_syntax::SyntaxTree, offset: u32) -> String {
    let tokens = tree.tokens();
    let index = tokens.partition_point(|t| t.start < offset).min(tokens.len().saturating_sub(1));
    let id = tx0_syntax::TokenId(u32::try_from(index).unwrap_or(0));
    crate::symbol(tree.token(id).parent())
}
