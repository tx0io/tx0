//! The same declaration, property and value, written twice in one block. The second
//! changes nothing and is usually left over from copying.

use tx0_css::kind::BLOCK;
use tx0_rule::Context;

use crate::syntax::declarations;

declare!(
    DuplicateDeclaration,
    "duplicate-declaration",
    Recommended,
    ["smell"],
    "a block repeats a declaration with the same value"
);

fn check(cx: &mut Context<'_>) {
    let blocks: Vec<_> = cx.nodes_of(BLOCK).collect();
    for block in blocks {
        let mut seen: Vec<(String, String, tx0_syntax::SyntaxNode<'_>)> = Vec::new();
        for decl in declarations(block) {
            let (name, value) = (decl.name(), decl.value_text());
            if name.is_empty() {
                continue;
            }
            let key = format!("{value}{}", if decl.important() { "!" } else { "" });
            if let Some((_, _, first)) = seen.iter().find(|(n, v, _)| *n == name && *v == key) {
                cx.report(decl.node, format!("`{name}: {value}` is declared above already"))
                    .label(*first, "the same declaration")
                    .emit();
            } else {
                seen.push((name, key, decl.node));
            }
        }
    }
}
