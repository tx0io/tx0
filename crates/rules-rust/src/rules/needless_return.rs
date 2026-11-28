use tx0_diagnostics::Applicability;
use tx0_rule::{Context, replace};
use tx0_rust::kind::{BLOCK, EXPR_STMT, FN, RETURN_EXPR};

declare! {
    /// `return x;` as the last statement of a function is `x`: a block's last expression is
    /// its value, and Rust code usually ends functions that way.
    NeedlessReturn, "needless-return", Strict, Note, ["style"],
    "a function ends with `return` where its last expression would do"
}

impl NeedlessReturn {
    fn run(cx: &mut Context<'_>) {
        for function in cx.nodes_of(FN) {
            let Some(body) = function.child(BLOCK) else { continue };
            let Some(last) = body.children().last() else { continue };
            let ret = if last.kind() == EXPR_STMT { last.first_child() } else { Some(last) };
            let Some(ret) = ret.filter(|r| r.kind() == RETURN_EXPR) else { continue };
            let value = ret.first_child().map_or(String::new(), |v| cx.text_of(v).to_owned());
            cx.report(ret, "this `return` is the last statement; the value alone does the same")
                .fix(Applicability::Safe, "drop `return`", vec![replace(last, value)])
                .emit();
        }
    }
}
