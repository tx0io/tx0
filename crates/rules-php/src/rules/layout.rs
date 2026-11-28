//! What the rules about layout share: the whitespace between the tokens of a file, where
//! the text of strings, heredocs and inline HTML is not included.

use tx0_php::kind::WHITESPACE;
use tx0_rule::Context;
use tx0_syntax::TokenId;

/// Every run of whitespace between tokens, with its offset in the file.
pub(crate) fn whitespace<'a>(cx: &Context<'a>) -> Vec<(u32, &'a str)> {
    let tree = cx.tree();
    let text = cx.text();
    let mut out = Vec::new();
    for id in tree.root().token_ids() {
        for piece in tree.token(TokenId(id)).leading_trivia().filter(|p| p.kind() == WHITESPACE) {
            let r = piece.text_range();
            if let Some(slice) = text.get(r.start as usize..r.end as usize) {
                out.push((r.start, slice));
            }
        }
    }
    out
}
