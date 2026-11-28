use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `#[ignore = "needs a database"]` tells the next reader why the test does not run and
    /// shows the reason in the test output; a bare `#[ignore]` says nothing.
    IgnoredTestReason, "ignored-test-without-reason", Strict, Warning, ["test", "maintainability"],
    "a test is marked `#[ignore]` without a reason"
}

impl IgnoredTestReason {
    fn run(cx: &mut Context<'_>) {
        for attr in cx.nodes_of(ATTR) {
            if path_text(attr) == "ignore"
                && !cx.text_of(attr).contains('=')
                && !cx.text_of(attr).contains('(')
            {
                cx.report(attr, "the test is ignored without a reason").emit();
            }
        }
    }
}
