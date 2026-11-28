use tx0_rule::Context;
use tx0_rust::kind::{GENERIC_ARGS, PATH, PATH_TYPE, TYPE_ARG};

use crate::syntax::path_text;

declare! {
    /// `Option<Option<T>>` has two kinds of nothing, and readers have to work out which
    /// `None` means what. An enum with named variants says it.
    NestedOption, "nested-option", Strict, Note, ["smell"],
    "an `Option` holds another `Option`"
}

impl NestedOption {
    fn run(cx: &mut Context<'_>) {
        for ty in cx.nodes_of(PATH_TYPE) {
            if path_text(ty) != "Option" {
                continue;
            }
            let Some(args) = ty.child(PATH).and_then(|p| p.child(GENERIC_ARGS)) else { continue };
            let Some(inner) =
                args.children().find(|a| a.kind() == TYPE_ARG).and_then(tx0_syntax::SyntaxNode::first_child)
            else {
                continue;
            };
            if inner.kind() == PATH_TYPE && path_text(inner) == "Option" {
                cx.report(ty, "`Option<Option<..>>` has two kinds of `None`")
                    .note("an enum with named variants says which is which")
                    .emit();
            }
        }
    }
}
