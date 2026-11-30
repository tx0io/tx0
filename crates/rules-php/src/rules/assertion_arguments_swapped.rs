use tx0_php::kind::{CLASS_CONST, LITERAL, METHOD_CALL, NAME_EXPR, STATIC_CALL};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use super::phpunit::{own_call, test_class};
use crate::syntax::{call_args, int_value, unparen};

rule! {
    /// `$this->assertSame($user->name(), 'Ann')`: `PHPUnit` takes the expected value first
    /// and the actual one second, and its failure message says so. With the two swapped, a
    /// failing test reports the literal as what the code returned and the result as what
    /// was expected, which sends the reader the wrong way.
    ///
    /// Reported is an equality or identity assertion of a test class whose second argument
    /// is a literal and whose first is not a literal or a constant.
    AssertionArgumentsSwapped,
    "assertion-arguments-swapped",
    Strict,
    Warning,
    ["maintainability"],
    "an assertion passes the actual value first and the expected literal second, so failures read backwards",
}

const COMPARING: &[&str] =
    &["assertequals", "assertsame", "assertnotequals", "assertnotsame", "assertequalscanonicalizing"];

/// Whether an argument is a fixed value: a literal, a negative number or a constant.
fn fixed(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    node.kind() == LITERAL || int_value(node).is_some() || matches!(node.kind(), NAME_EXPR | CLASS_CONST)
}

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
        if unparen(second).kind() == LITERAL && !fixed(first) && test_class(call).is_some() {
            found.push(second);
        }
    }
    for literal in found {
        cx.report(literal, "the expected value comes first in PHPUnit assertions")
            .note("swap the arguments so that a failure names expected and actual correctly")
            .emit();
    }
}
