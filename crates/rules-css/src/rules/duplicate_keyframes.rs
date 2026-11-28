//! Two `@keyframes` with the same name in one stylesheet. The later replaces the earlier
//! entirely.

use tx0_css::kind::{AT_RULE, PRELUDE};
use tx0_rule::Context;

use crate::syntax::{at_rule_name, collapsed};

declare!(
    DuplicateKeyframes,
    "duplicate-keyframes",
    Recommended,
    ["bug"],
    "two keyframe animations have the same name"
);

fn check(cx: &mut Context<'_>) {
    let rules: Vec<_> = cx.nodes_of(AT_RULE).filter(|r| at_rule_name(*r) == "keyframes").collect();
    let mut seen: Vec<(String, Option<String>, tx0_syntax::SyntaxNode<'_>)> = Vec::new();
    for rule in rules {
        let Some(prelude) = rule.child(PRELUDE) else { continue };
        let name = collapsed(prelude);
        let context = rule.parent().and_then(tx0_syntax::SyntaxNode::parent).map(collapsed);
        if name.contains(['$', '@', '{']) {
            continue;
        }
        if let Some((_, _, first)) = seen.iter().find(|(n, c, _)| *n == name && *c == context) {
            cx.report(prelude, format!("`@keyframes {name}` is defined above already"))
                .label(*first, "replaced by this one")
                .emit();
        } else {
            seen.push((name, context, rule));
        }
    }
}
