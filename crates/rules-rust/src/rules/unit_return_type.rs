use tx0_rule::Context;
use tx0_rust::kind::*;

declare! {
    /// A function without a return type returns `()`; writing `-> ()` adds nothing.
    UnitReturnType, "unit-return-type", Strict, Warning, ["style"],
    "a function declares `-> ()`, which is the default return type"
}

impl UnitReturnType {
    fn run(cx: &mut Context<'_>) {
        for function in cx.nodes_of(FN) {
            let Some(ret) = function.child(RET_TYPE) else { continue };
            let Some(ty) = ret.first_child() else { continue };
            if ty.kind() == TUPLE_TYPE && ty.first_child().is_none() {
                cx.report(ret, "`-> ()` is the default and can be left out").emit();
            }
        }
    }
}
