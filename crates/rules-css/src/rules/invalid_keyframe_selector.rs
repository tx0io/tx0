//! A keyframe selector other than `from`, `to` or a percentage from 0 % to 100 %, such as
//! `50` without `%`. The keyframe is ignored.

use tx0_css::kind::{AT_RULE, BLOCK, RULE, SELECTOR_LIST};
use tx0_rule::Context;

use crate::syntax::{at_rule_name, collapsed};

declare!(
    InvalidKeyframeSelector,
    "invalid-keyframe-selector",
    Default,
    ["bug"],
    "a keyframe selector is not from, to or a percentage"
);

fn valid(selector: &str) -> bool {
    let s = selector.trim().to_ascii_lowercase();
    if s == "from" || s == "to" || s.contains(['$', '@', '{', '(']) {
        return true;
    }
    s.strip_suffix('%').and_then(|n| n.parse::<f64>().ok()).is_some_and(|n| (0.0..=100.0).contains(&n))
        || s.starts_with("entry")
        || s.starts_with("exit")
        || s.starts_with("cover")
        || s.starts_with("contain")
}

fn check(cx: &mut Context<'_>) {
    let blocks: Vec<_> = cx
        .nodes_of(AT_RULE)
        .filter(|r| at_rule_name(*r).ends_with("keyframes"))
        .filter_map(|r| r.child(BLOCK))
        .collect();
    for block in blocks {
        for rule in block.children().filter(|c| c.kind() == RULE) {
            let Some(selectors) = rule.child(SELECTOR_LIST) else { continue };
            let text = collapsed(selectors);
            if let Some(bad) = text.split(',').find(|s| !valid(s)) {
                cx.report(selectors, format!("`{}` is not a keyframe selector", bad.trim())).emit();
            }
        }
    }
}
