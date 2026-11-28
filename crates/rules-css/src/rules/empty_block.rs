//! A rule with an empty block. It styles nothing; it is usually left over from editing.
//! A block with a comment is taken as a deliberate placeholder.

use tx0_css::kind::{BLOCK, RULE};
use tx0_rule::Context;

declare!(EmptyBlock, "empty-block", Recommended, ["smell"], "a rule has an empty block");

fn check(cx: &mut Context<'_>) {
    let rules: Vec<_> = cx.nodes_of(RULE).collect();
    for rule in rules {
        let Some(block) = rule.child(BLOCK) else { continue };
        let empty = block.children().next().is_none() && block.token_ids().len() == 2;
        let commented =
            block.tokens().any(|t| t.leading_trivia().any(|p| p.class() == tx0_syntax::TriviaClass::Comment));
        if empty && !commented {
            cx.report(rule, "the block is empty").emit();
        }
    }
}
