//! A selector list with an empty entry, as `a, , b` or `a, {`. The whole list is invalid
//! and the rule never applies.

use tx0_css::kind::{COMMA, L_BRACE, SELECTOR_LIST};
use tx0_rule::Context;

declare!(
    EmptySelectorInList,
    "empty-selector-in-list",
    Default,
    ["bug"],
    "a selector list has an empty entry"
);

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for list in cx.nodes_of(SELECTOR_LIST) {
        let commas: Vec<_> = list.child_tokens().filter(|t| t.kind() == COMMA).collect();
        for comma in commas {
            let next = comma.next_token().map(tx0_syntax::SyntaxToken::kind);
            let previous = comma.prev_token().map(tx0_syntax::SyntaxToken::kind);
            let leading = comma.id().0 == list.token_ids().start;
            if next == Some(COMMA) || next == Some(L_BRACE) || leading || previous == Some(COMMA) {
                found.push(list);
                break;
            }
        }
    }
    for list in found {
        cx.report(list, "the selector list has an empty entry, which makes the rule invalid").emit();
    }
}
