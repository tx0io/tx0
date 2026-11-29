use tx0_rule::Context;
use tx0_rust::kind::INDEX_EXPR;

use crate::syntax::in_test;
use crate::syntax::one_line_cut;

declare! {
    /// `v[i]` panics when `i` is out of bounds, and `map[&key]` when the key is missing.
    /// For code that must not panic, `get` returns an `Option` instead. This lists every
    /// index and slice expression outside tests.
    IndexOutsideTests, "index-outside-tests", Strict, Note, ["smell"],
    "an index or slice expression, which can panic, is used outside tests"
}

impl IndexOutsideTests {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(INDEX_EXPR) {
            if in_test(cx, expr) {
                continue;
            }
            let text = one_line_cut(cx, expr);
            cx.report(expr, format!("`{text}` panics if the index is out of range")).emit();
        }
    }
}
