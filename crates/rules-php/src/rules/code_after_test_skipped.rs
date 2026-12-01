use tx0_php::kind::{BLOCK, COLON_BLOCK, EMPTY_STMT, INLINE_HTML_STMT};
use tx0_rule::Context;

use super::phpunit::{own_call, statement_call, test_class};
use crate::syntax::jumps;

rule! {
    /// `$this->markTestSkipped('flaky'); $this->assertSame(...)`: `markTestSkipped`,
    /// `markTestIncomplete` and `fail` throw, so the statements after them in the same block
    /// never run. A test meant to be skipped only sometimes needs the call inside a
    /// condition; otherwise the code after it is dead and its checks are not made.
    ///
    /// Reported is the first statement after such a call of the test case, in a test class,
    /// in the same block, unless it is a `return` or another jump. Tests disabled on purpose
    /// often keep their body after `markTestSkipped`, so the rule is not in the recommended
    /// set.
    CodeAfterTestSkipped,
    "code-after-test-skipped",
    Strict,
    Warning,
    ["bug", "test"],
    "code follows `markTestSkipped`, `markTestIncomplete` or `fail`, so it never runs",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("markTest") && !cx.text_has("fail(") {
        return;
    }
    let mut found = Vec::new();
    for block in cx.nodes_of(BLOCK).chain(cx.nodes_of(COLON_BLOCK)) {
        let statements: Vec<_> =
            block.children().filter(|s| !matches!(s.kind(), EMPTY_STMT | INLINE_HTML_STMT)).collect();
        let stop = statements.iter().position(|s| {
            statement_call(*s)
                .and_then(own_call)
                .is_some_and(|n| matches!(n.as_str(), "marktestskipped" | "marktestincomplete" | "fail"))
        });
        let Some(stop) = stop else { continue };
        let Some(&next) = statements.get(stop + 1) else { continue };
        if jumps(next) {
            continue;
        }
        if test_class(block).is_none() {
            continue;
        }
        let name = statement_call(statements[stop]).and_then(own_call).map_or("fail", |n| match n.as_str() {
            "marktestskipped" => "markTestSkipped",
            "marktestincomplete" => "markTestIncomplete",
            _ => "fail",
        });
        found.push((next, name));
    }
    for (stmt, name) in found {
        cx.report(stmt, format!("this never runs: `{name}` before it throws"))
            .note("put the call inside a condition, or remove the code after it")
            .emit();
    }
}
