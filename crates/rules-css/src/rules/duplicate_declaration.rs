//! The same declaration, property and value, written twice in one block. The second
//! changes nothing and is usually left over from copying.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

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
    // The first declaration of each name and value in the block.
    let mut seen: HashMap<(String, String), tx0_syntax::SyntaxNode<'_>> = HashMap::new();
    for block in blocks {
        seen.clear();
        for decl in declarations(block) {
            let name = decl.name();
            if name.is_empty() {
                continue;
            }
            let value = decl.value_text();
            let key = format!("{value}{}", if decl.important() { "!" } else { "" });
            match seen.entry((name, key)) {
                Entry::Occupied(first) => {
                    let (first, name) = (*first.get(), &first.key().0);
                    cx.report(decl.node, format!("`{name}: {value}` is declared above already"))
                        .label(first, "the same declaration")
                        .emit();
                }
                Entry::Vacant(slot) => {
                    slot.insert(decl.node);
                }
            }
        }
    }
}
