use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::STRING;
use tx0_rule::{Context, Rule};

use super::info;

/// Long lines are cut off or wrapped in editors, terminals and side-by-side diffs, and the
/// end of the line, where an argument or a condition may hide, is the part that gets
/// missed. `gofmt` does not wrap lines, so they stay as written.
///
/// Characters are counted, with a tab as one. Lines of import declarations, lines whose
/// last token is a string literal or a struct tag, which cannot be broken without changing
/// the value, and lines with a URL are left alone. The maximum is the parameter
/// `max_length`, 150 by default.
pub(crate) struct LongLine(RuleInfo);

impl LongLine {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "long-line",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a line is longer than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_length".to_owned(),
            default: ParamValue::Integer(150),
            description: "the most characters a line may have".to_owned(),
        }];
        Self(info)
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
        let max = usize::try_from(cx.integer("max_length")).unwrap_or(usize::MAX);
        let text = cx.text();
        let root = cx.tree().root();
        let mut offset = 0usize;
        let mut found = Vec::new();
        for line in text.split_inclusive('\n') {
            let start = offset;
            offset += line.len();
            let content = line.trim_end_matches(['\n', '\r']);
            // A character takes at least one byte.
            if content.len() <= max {
                continue;
            }
            let length = content.chars().count();
            if length <= max {
                continue;
            }
            let trimmed = content.trim_start();
            if !trimmed.starts_with("import ") && !trimmed.starts_with('"') && !content.contains("://") {
                found.push((start, start + content.len(), length));
            }
        }
        if found.is_empty() {
            return;
        }
        // The last token that starts on each line; a string literal there cannot be broken.
        let tree = cx.tree();
        let ids = root.token_ids();
        let raw = &tree.tokens()[ids.start as usize..ids.end as usize];
        found.retain(|&(start, end, _)| {
            let mut at = raw.partition_point(|t| (t.start as usize) < end);
            // Inserted tokens, such as automatic semicolons, have no text and do not count.
            let last = loop {
                if at == 0 {
                    break None;
                }
                at -= 1;
                let token = tree.token(tx0_syntax::TokenId(ids.start + u32::try_from(at).unwrap_or(0)));
                if !token.text().is_empty() {
                    break Some(token);
                }
            };
            !last.is_some_and(|t| t.text_range().start as usize >= start && t.kind() == STRING)
        });
        for (start, end, length) in found {
            let (start, end) =
                (u32::try_from(start).unwrap_or(u32::MAX), u32::try_from(end).unwrap_or(u32::MAX));
            let symbol = crate::symbol(covering(root, start));
            cx.report_span(
                tx0_diagnostics::Span::new(start, end),
                symbol,
                format!("this line has {length} characters, more than {max}"),
            )
            .emit();
        }
    }
}

/// The deepest node that contains a byte offset.
fn covering(root: tx0_syntax::SyntaxNode<'_>, at: u32) -> tx0_syntax::SyntaxNode<'_> {
    let mut node = root;
    while let Some(child) = node.children().find(|c| c.text_range().start <= at && at < c.text_range().end) {
        node = child;
    }
    node
}
