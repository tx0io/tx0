use tx0_php::kind::{METHOD_CALL, STATIC_CALL};
use tx0_rule::Context;

use super::phpunit::{own_call, test_class};
use crate::syntax::{call_args, may_vary, same_tokens_any_case};

rule! {
    /// `$this->assertSame($expected, $expected)` compares a value with itself, so it passes
    /// whatever the code under test does; usually one side was meant to be the actual
    /// result. Expressions that call something, which may give a different value the second
    /// time, are left alone.
    ///
    /// Reported is an equality or identity assertion of a test class whose first two
    /// arguments are written the same.
    AssertionComparesValueToItself,
    "assertion-compares-value-to-itself",
    Recommended,
    Warning,
    ["bug"],
    "an assertion compares a value with itself, so it always passes or always fails",
}

const COMPARING: &[&str] = &[
    "assertequals",
    "assertsame",
    "assertnotequals",
    "assertnotsame",
    "assertequalscanonicalizing",
    "assertequalsignoringcase",
    "assertequalswithdelta",
];

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("assert") {
        return;
    }
    let mut found = Vec::new();
    for call in cx.nodes_of(METHOD_CALL).chain(cx.nodes_of(STATIC_CALL)) {
        let Some(name) = own_call(call) else { continue };
        if !COMPARING.contains(&name.as_str()) {
            continue;
        }
        let mut args = call_args(call);
        let (Some(first), Some(second)) = (args.next(), args.next()) else { continue };
        if same_tokens_any_case(first, second) && !may_vary(first) && test_class(call).is_some() {
            found.push(call);
        }
    }
    for call in found {
        cx.report(call, "both sides of this assertion are the same expression").emit();
    }
}
