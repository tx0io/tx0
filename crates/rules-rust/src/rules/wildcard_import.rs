use tx0_rule::Context;
use tx0_rust::kind::{STAR, USE, USE_TREE};

use crate::syntax::{in_test, path_text};

declare! {
    /// `use module::*` brings in every public name of a module, so a reader cannot tell
    /// where a name comes from, and a new item in the module can clash with a local name.
    /// Preludes, which exist to be glob-imported, `super::*` in test modules, and enum
    /// variants in their own module are left alone.
    WildcardImport, "wildcard-import", Strict, Note, ["style"],
    "a `use` imports every name of a module with `*`"
}

impl WildcardImport {
    fn run(cx: &mut Context<'_>) {
        for tree in cx.nodes_of(USE_TREE) {
            if tree.child_token(STAR).is_none() || in_test(cx, tree) {
                continue;
            }
            let mut prefix = path_text(tree);
            for ancestor in tree.ancestors().take_while(|a| a.kind() != USE) {
                if ancestor.kind() == USE_TREE && ancestor != tree {
                    let outer = path_text(ancestor);
                    prefix = if prefix.is_empty() { outer } else { format!("{outer}::{prefix}") };
                }
            }
            if prefix.ends_with("prelude") || prefix == "super" || prefix.is_empty() || prefix == "self" {
                continue;
            }
            cx.report(tree, format!("`{prefix}::*` imports every name of the module")).emit();
        }
    }
}
