use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Passing a constructor of the default value is what `unwrap_or_default` and `or_default`
    /// do by name.
    UnwrapOrDefaultClosure, "default-by-closure", Strict, Warning, ["style"],
    "`unwrap_or_else(Vec::new)` or `or_insert_with(Default::default)` spells out `unwrap_or_default()` or `or_default()`"
}

impl UnwrapOrDefaultClosure {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            let better = if c.named("unwrap_or_else") {
                "unwrap_or_default()"
            } else if c.named("or_insert_with") {
                "or_default()"
            } else {
                continue;
            };
            let Some(arg) = c.arguments().next() else { continue };
            let path = if arg.kind() == PATH_EXPR { path_text(arg) } else { String::new() };
            let default = matches!(
                path.as_str(),
                "Vec::new"
                    | "String::new"
                    | "Default::default"
                    | "HashMap::new"
                    | "HashSet::new"
                    | "BTreeMap::new"
                    | "BTreeSet::new"
                    | "VecDeque::new"
            );
            if default {
                cx.report(call, format!("`{better}` says this by name")).emit();
            }
        }
    }
}
