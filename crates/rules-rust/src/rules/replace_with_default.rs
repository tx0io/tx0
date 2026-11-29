use tx0_rule::Context;
use tx0_rust::kind::{CALL_EXPR, MACRO_CALL};
use tx0_syntax::SyntaxNode;

use crate::syntax::one_line_cut;
use crate::syntax::{Call, macro_args, macro_name, unparen};

declare! {
    /// `mem::replace(&mut v, Vec::new())` and `mem::replace(&mut x, Default::default())` are
    /// `mem::take(&mut v)`, which says that the old value is taken and the default left.
    ReplaceWithDefault, "replace-with-default", Strict, Note, ["style"],
    "`mem::replace` puts a default value in place, which `mem::take` does"
}

fn default_value(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if let Some(call) = Call::of(expr) {
        return call.arguments().next().is_none()
            && (call.path_ends_with(&["Default", "default"])
                || call.path_ends_with(&["String", "new"])
                || call.path_ends_with(&["Vec", "new"])
                || call.path_ends_with(&["HashMap", "new"])
                || call.path_ends_with(&["BTreeMap", "new"])
                || call.path_ends_with(&["HashSet", "new"]));
    }
    expr.kind() == MACRO_CALL
        && macro_name(expr) == Some("vec")
        && macro_args(expr).is_some_and(|a| a.is_empty())
}

impl ReplaceWithDefault {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            if !c.path_ends_with(&["mem", "replace"]) {
                continue;
            }
            let args: Vec<_> = c.arguments().collect();
            if let [target, value] = args.as_slice()
                && default_value(*value)
            {
                let text = one_line_cut(cx, *target);
                cx.report(call, format!("`mem::take({text})` does this")).emit();
            }
        }
    }
}
