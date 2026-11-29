use tx0_rule::Context;
use tx0_rust::kind::{BLOCK, BLOCK_EXPR, UNSAFE_KW};

use crate::syntax::{comments_before, statement_of};

declare! {
    /// An `unsafe` block tells the compiler to trust the code with obligations it cannot
    /// check. A `// SAFETY:` comment saying why those obligations hold makes the reasoning
    /// reviewable and lets the next editor know what must stay true. The comment may stand
    /// before the statement, before the block, or at the start of the block.
    UndocumentedUnsafeBlock, "undocumented-unsafe-block", Recommended, Warning, ["security"],
    "an `unsafe` block has no `// SAFETY:` comment"
}

fn mentions_safety(comments: &str) -> bool {
    comments.to_ascii_lowercase().contains("safety")
}

impl UndocumentedUnsafeBlock {
    fn run(cx: &mut Context<'_>) {
        for block in cx.nodes_of(BLOCK_EXPR) {
            let Some(keyword) = block.child_token(UNSAFE_KW) else { continue };
            let mut comments = comments_before(keyword);
            if let Some(first) = statement_of(block).first_token() {
                comments.push_str(&comments_before(first));
            }
            if let Some(body) = block.child(BLOCK) {
                for token in body.tokens().take(2) {
                    comments.push_str(&comments_before(token));
                }
            }
            // A comment on the line before, when the block is part of a longer expression.
            let mut previous = keyword.prev_token();
            for _ in 0..8 {
                let Some(token) = previous else { break };
                comments.push_str(&comments_before(token));
                if token.text().contains(&b'\n')
                    || cx
                        .text()
                        .get(token.text_range().end as usize..keyword.text_range().start as usize)
                        .is_none_or(|between| between.contains('\n'))
                {
                    break;
                }
                previous = token.prev_token();
            }
            if !mentions_safety(&comments) {
                cx.report(block, "this `unsafe` block does not say why it is sound")
                    .note("add a `// SAFETY:` comment with the reasoning")
                    .emit();
            }
        }
    }
}
