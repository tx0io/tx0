use std::collections::BTreeMap;

use tx0_php::kind::*;
use tx0_rule::Context;

rule! {
    /// The same string of ten characters or more written three times or more in one file:
    /// a change to one copy misses the others, and a typo in one goes unnoticed. A
    /// constant names it once. Array keys, attribute arguments and strings with only
    /// spaces and punctuation are left alone.
    RepeatedStringLiteral,
    "repeated-string-literal",
    Strict,
    Note,
    ["maintainability"],
    "the same string literal is repeated in a file",
}

fn check(cx: &mut Context<'_>) {
    let mut seen: BTreeMap<&[u8], Vec<tx0_syntax::SyntaxNode<'_>>> = BTreeMap::new();
    for literal in cx.nodes_of(LITERAL) {
        let Some(token) = literal.first_token().filter(|t| t.kind() == STRING) else { continue };
        let text = token.text();
        if text.len() < 12 || !text.iter().any(u8::is_ascii_alphabetic) {
            continue;
        }
        let key = literal.parent().is_some_and(|p| {
            p.kind() == ARRAY_ELEMENT && p.first_child() == Some(literal) && p.children().count() > 1
        });
        if key || literal.ancestors().any(|a| a.kind() == ATTRIBUTE_LIST) {
            continue;
        }
        seen.entry(text).or_default().push(literal);
    }
    let mut found: Vec<_> =
        seen.into_values().filter(|uses| uses.len() >= 3).map(|uses| (uses[0], uses.len())).collect();
    found.sort_by_key(|(n, _)| n.text_range().start);
    for (first, count) in found {
        let text = crate::syntax::one_line(cx, first);
        cx.report(first, format!("{text} is written {count} times in this file"))
            .note("name it with a constant")
            .emit();
    }
}
