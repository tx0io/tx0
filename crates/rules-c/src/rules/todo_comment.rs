use tx0_c::kind::{BLOCK_COMMENT, LINE_COMMENT, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `/* TODO: handle errors */`: work that was left for later, which a tracker keeps better
/// than the code does. The markers must be written in capitals as words of their own.
pub(crate) struct TodoComment(RuleInfo);

impl TodoComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "todo-comment",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a comment marks work left to do with `TODO`, `FIXME` or `XXX`",
        ))
    }
}

impl Default for TodoComment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TodoComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // A marker in a comment is also a marker in the text: only comments that hold one of
        // these places are read.
        let text = cx.text();
        let mut places: Vec<u32> = ["TODO", "FIXME", "XXX"]
            .iter()
            .flat_map(|marker| text.match_indices(marker))
            .map(|(at, _)| u32::try_from(at).unwrap_or(u32::MAX))
            .collect();
        if places.is_empty() {
            return;
        }
        places.sort_unstable();
        let Some(unit) = cx.nodes_of(TRANSLATION_UNIT).next() else { return };
        let mut found = Vec::new();
        for token in unit.tokens() {
            for piece in token.leading_trivia() {
                if piece.kind() != LINE_COMMENT && piece.kind() != BLOCK_COMMENT {
                    continue;
                }
                let range = piece.text_range();
                let first = places.partition_point(|&at| at < range.start);
                if places.get(first).is_none_or(|&at| at >= range.end) {
                    continue;
                }
                if let Some(marker) = marker(piece.text()) {
                    found.push((piece.text_range(), marker, token));
                }
            }
        }
        for (range, marker, token) in found {
            let symbol = crate::symbol(token.parent());
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                symbol,
                format!("`{marker}` marks work left to do"),
            )
            .emit();
        }
    }
}

/// The marker a comment holds as a word of its own.
fn marker(text: &[u8]) -> Option<&'static str> {
    let words = text.split(|c| !(c.is_ascii_alphanumeric() || *c == b'_'));
    for word in words {
        match word {
            b"TODO" => return Some("TODO"),
            b"FIXME" => return Some("FIXME"),
            b"XXX" => return Some("XXX"),
            _ => {}
        }
    }
    None
}
