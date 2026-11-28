use tx0_rule::Context;
use tx0_rust::kind::{IDENT_PAT, MATCH_ARM, MATCH_ARM_LIST, MATCH_GUARD, NAME};
use tx0_syntax::SyntaxNode;

use crate::syntax::same_tokens;

declare! {
    /// Two arms of a `match` with the same body can be one arm with an or-pattern, which says
    /// that the cases are handled alike on purpose and keeps them from drifting apart.
    ///
    /// Only arms without guards and without bindings are compared, so that merging them is
    /// always possible, and bodies of more than a few tokens, so that short placeholders as
    /// `{}` or `None` are left alone.
    IdenticalMatchArms, "identical-match-arms", Strict, Warning, ["smell"],
    "two arms of a `match` have the same body"
}

fn body(arm: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    arm.children().last().filter(|b| b.kind() != MATCH_GUARD)
}

fn mergeable(arm: SyntaxNode<'_>) -> bool {
    arm.child(MATCH_GUARD).is_none()
        && !arm.descendants().any(|d| {
            d.kind() == IDENT_PAT
                && d.child(NAME).is_some_and(|n| n.text().first().is_some_and(u8::is_ascii_lowercase))
        })
}

impl IdenticalMatchArms {
    fn run(cx: &mut Context<'_>) {
        for list in cx.nodes_of(MATCH_ARM_LIST) {
            let arms: Vec<SyntaxNode<'_>> = list.children().filter(|c| c.kind() == MATCH_ARM).collect();
            for (i, arm) in arms.iter().enumerate() {
                let Some(b) = body(*arm) else { continue };
                if b.tokens().count() < 5 || !mergeable(*arm) {
                    continue;
                }
                let earlier = arms[..i]
                    .iter()
                    .find(|e| mergeable(**e) && body(**e).is_some_and(|eb| same_tokens(eb, b)));
                if let Some(earlier) = earlier {
                    cx.report(*arm, "this arm has the same body as an earlier one")
                        .label(*earlier, "the same body")
                        .note("join the patterns with `|`")
                        .emit();
                }
            }
        }
    }
}
