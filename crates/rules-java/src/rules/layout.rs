//! Questions about how code is laid out on lines, for the rules on layout: where lines
//! start, how they are indented and which tokens share a line.

use tx0_syntax::{SyntaxNode, SyntaxToken};

/// The offset where the line holding `offset` starts.
pub(crate) fn line_start(text: &[u8], offset: u32) -> usize {
    let offset = (offset as usize).min(text.len());
    text[..offset].iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1)
}

/// The spaces and tabs that start the line holding `offset`.
pub(crate) fn indent_at(text: &[u8], offset: u32) -> &[u8] {
    let start = line_start(text, offset);
    let len = text[start..].iter().take_while(|b| **b == b' ' || **b == b'\t').count();
    &text[start..start + len]
}

/// The width of an indentation, with a tab counted as reaching the next multiple of 8.
pub(crate) fn width(indent: &[u8]) -> usize {
    indent.iter().fold(0, |w, b| if *b == b'\t' { (w / 8 + 1) * 8 } else { w + 1 })
}

/// Whether only spaces and tabs come before `offset` on its line.
pub(crate) fn starts_line(text: &[u8], offset: u32) -> bool {
    let start = line_start(text, offset);
    text[start..offset as usize].iter().all(|b| *b == b' ' || *b == b'\t')
}

/// Whether two offsets lie on the same line.
pub(crate) fn same_line(text: &[u8], a: u32, b: u32) -> bool {
    let (low, high) = if a <= b { (a, b) } else { (b, a) };
    !text.get(low as usize..(high as usize).min(text.len())).unwrap_or_default().contains(&b'\n')
}

/// Whether a token is the first on its line.
pub(crate) fn token_starts_line(token: SyntaxToken<'_>) -> bool {
    starts_line(token.tree().text(), token.text_range().start)
}

/// The first token with text of a node.
pub(crate) fn first_real_token(node: SyntaxNode<'_>) -> Option<SyntaxToken<'_>> {
    node.tokens().find(|t| !t.text().is_empty())
}

/// The token with text before a token, if any.
pub(crate) fn previous_real(token: SyntaxToken<'_>) -> Option<SyntaxToken<'_>> {
    let mut current = token.prev_token();
    while let Some(t) = current {
        if !t.text().is_empty() {
            return Some(t);
        }
        current = t.prev_token();
    }
    None
}

/// Whether a node spans more than one line.
pub(crate) fn multiline(node: SyntaxNode<'_>) -> bool {
    let range = node.text_range();
    !same_line(node.tree().text(), range.start, range.end)
}
