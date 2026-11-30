use tx0_php::kind::{BLOCK, METHOD_DECL, TRY_STMT};
use tx0_rule::Context;

use super::phpunit::{is_assertion, own_call, statement_call, test_class};
use crate::syntax::call_args;

rule! {
    /// `$this->expectException(InvalidArgumentException::class); $order = $factory->make($input);
    /// $this->assertNull($order);`: when the exception comes, as the test expects, the
    /// method stops at the call that throws, and the assertions after it never run. When it
    /// does not come, the test fails anyway. Either way the trailing assertions check
    /// nothing. Assert what must hold before the throwing call, or move such checks to a
    /// test of their own.
    ///
    /// Reported is the first of the assertions that end a test method after an
    /// `expectException...()` call and at least one other statement. Methods with a `try`
    /// and tests that expect assertion failures themselves are left alone.
    AssertionAfterExpectedException,
    "assertion-after-expected-exception",
    Recommended,
    Warning,
    ["bug"],
    "an assertion follows the call that is expected to throw, so it never runs",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("expectException") {
        return;
    }
    let mut found = Vec::new();
    for method in cx.nodes_of(METHOD_DECL) {
        let Some(body) = method.child(BLOCK) else { continue };
        let statements: Vec<_> = body.children().collect();
        let expect = statements.iter().rposition(|s| {
            statement_call(*s).is_some_and(|c| {
                own_call(c).is_some_and(|n| n.as_str().starts_with("expectexception"))
                    && !call_args(c).any(|a| {
                        let text = String::from_utf8_lossy(a.text());
                        text.contains("Assertion") || text.contains("ExpectationFailed")
                    })
            })
        });
        let Some(expect) = expect else { continue };
        let trailing = statements.iter().rev().take_while(|s| is_assertion(**s)).count();
        let first_trailing = statements.len() - trailing;
        if trailing == 0 || first_trailing <= expect + 1 {
            continue;
        }
        if body.descendants().any(|d| d.kind() == TRY_STMT) || test_class(method).is_none() {
            continue;
        }
        found.push(statements[first_trailing]);
    }
    for stmt in found {
        cx.report(stmt, "this assertion never runs: the call before it is expected to throw")
            .note("when the exception comes, the test method stops where it is thrown")
            .emit();
    }
}
