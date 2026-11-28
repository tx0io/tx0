use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `let result = compute(); result` names a value for one line; the block can end with
    /// `compute()` itself.
    LetAndReturn, "let-then-return", Strict, Warning, ["style"],
    "a block binds a value with `let` only to return it on the next line"
}

impl LetAndReturn {
    fn run(cx: &mut Context<'_>) {
        for block in cx.nodes_of(BLOCK) {
            let items: Vec<_> = block_items(block).collect();
            let [.., last_let, tail] = items.as_slice() else { continue };
            if last_let.kind() != LET_STMT
                || last_let.child(LET_ELSE).is_some()
                || attrs(*last_let).next().is_some()
            {
                continue;
            }
            let Some(pattern) = last_let.first_child().filter(|p| {
                p.kind() == IDENT_PAT
                    && p.first_child().is_some_and(|c| c.kind() == NAME)
                    && p.children().count() == 1
            }) else {
                continue;
            };
            let Some(name) = pattern.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token).map(text)
            else {
                continue;
            };
            if last_let.children().any(|c| is_type(c.kind())) {
                continue;
            }
            if simple_name(*tail) != Some(name) {
                continue;
            }
            cx.report(*tail, format!("`{name}` is bound only to be returned"))
                .note("end the block with the expression itself")
                .emit();
        }
    }
}
