use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// A `new()` that takes nothing is a default constructor; implementing `Default` as well
    /// lets the type work with `unwrap_or_default`, `#[derive(Default)]` on containing types and
    /// struct update syntax.
    NewWithoutDefault, "new-without-default", Strict, Warning, ["style"],
    "a public type has `new()` without arguments but does not implement `Default`"
}

impl NewWithoutDefault {
    fn run(cx: &mut Context<'_>) {
        let defaults: Vec<String> = cx
            .nodes_of(IMPL)
            .filter(|i| i.children().any(|c| c.kind() == PATH_TYPE && path_text(c) == "Default"))
            .filter_map(|i| i.children().filter(|c| c.kind() == PATH_TYPE).last().map(path_text))
            .collect();
        let derived: Vec<String> = cx
            .nodes_of(ATTR)
            .filter(|a| path_text(*a) == "derive" && cx.text_of(*a).contains("Default"))
            .filter_map(|a| a.parent().and_then(item_name).map(str::to_owned))
            .collect();
        for imp in cx.nodes_of(IMPL) {
            if imp.child_token(FOR_KW).is_some() || imp.child(GENERIC_PARAMS).is_some() {
                continue;
            }
            let Some(ty) = imp.children().find(|c| c.kind() == PATH_TYPE) else { continue };
            let name = path_text(ty);
            if defaults.contains(&name) || derived.contains(&name) {
                continue;
            }
            let Some(items) = imp.child(ASSOC_ITEM_LIST) else { continue };
            for function in items.children().filter(|c| c.kind() == FN) {
                if item_name(function) != Some("new")
                    || function.child(VISIBILITY).is_none_or(|v| cx.text_of(v) != "pub")
                {
                    continue;
                }
                let no_args = function.child(PARAM_LIST).is_some_and(|p| p.children().next().is_none());
                let returns_self = function
                    .child(RET_TYPE)
                    .and_then(tx0_syntax::SyntaxNode::first_child)
                    .is_some_and(|r| path_text(r) == "Self" || path_text(r) == name);
                if no_args && returns_self {
                    cx.report(
                        function.child(NAME).unwrap_or(function),
                        format!("`{name}::new()` takes no arguments but `{name}` has no `Default`"),
                    )
                    .emit();
                }
            }
        }
    }
}
