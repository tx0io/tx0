use tx0_diagnostics::Applicability;
use tx0_rule::{Context, replace};
use tx0_rust::kind::{BLOCK, CALL_EXPR, CLOSURE_EXPR, FN, RETURN_EXPR, TRY_EXPR};

use crate::syntax::Call;
use crate::syntax::one_line_cut;

declare! {
    /// `Ok(x?)` as the value of a function unwraps `x` only to wrap it again; `x` does the
    /// same, when the error types agree, which they usually do. Reported for the tail of a
    /// function body and for `return`.
    NeedlessQuestionMark, "needless-question-mark", Strict, Note, ["style"],
    "`Ok(x?)` or `Some(x?)` is returned where `x` would do"
}

impl NeedlessQuestionMark {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            let Some(path) = c.path() else { continue };
            if path != "Ok" && path != "Some" {
                continue;
            }
            // `Ok::<_, E>(x?)` names the error type the `?` converts to: `x` alone would not
            // convert, and often would not infer.
            if c.callee.descendants().any(|n| n.kind() == tx0_rust::kind::GENERIC_ARGS) {
                continue;
            }
            let args: Vec<_> = c.arguments().collect();
            let [arg] = args.as_slice() else { continue };
            if arg.kind() != TRY_EXPR {
                continue;
            }
            let returned = call.parent().is_some_and(|p| {
                p.kind() == RETURN_EXPR
                    || (p.kind() == BLOCK
                        && p.children().last() == Some(call)
                        && p.parent().is_some_and(|f| f.kind() == FN || f.kind() == CLOSURE_EXPR))
            });
            if !returned {
                continue;
            }
            let Some(inner) = arg.first_child() else { continue };
            let text = one_line_cut(cx, inner);
            let edit = replace(call, cx.text_of(inner));
            cx.report(call, format!("`{path}({text}?)` is `{text}` when the error types agree"))
                .fix(Applicability::Unsafe, format!("replace with `{text}`"), vec![edit])
                .emit();
        }
    }
}
