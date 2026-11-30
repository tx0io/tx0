use tx0_php::kind::{
    BLOCK, CATCH_CLAUSE, METHOD_CALL, NAMED_TYPE, NAMESPACE_DECL, STATIC_CALL, THROW_EXPR, TRY_STMT,
    USE_ITEM, VARIABLE, VARIABLE_VARIABLE,
};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use super::phpunit::{own_call, statement_call, test_class};
use crate::syntax::variable_name;

rule! {
    /// `try { $parser->parse($bad); $this->fail('no exception'); } catch (\Exception $e) {}`
    /// never fails: `fail()` works by throwing an `AssertionFailedError`, which is itself an
    /// exception, and the `catch` that follows takes it. The test passes whether or not the
    /// code throws. Catch the exception class that is expected, look at the caught
    /// exception, or use `expectException()`.
    ///
    /// Reported is a `fail()` call in a `try` block of a test class whose `catch` takes
    /// `Exception`, `Throwable`, `RuntimeException` or the failure itself, and neither looks
    /// at the caught exception, nor throws, nor fails again.
    PhpunitFailCaught,
    "phpunit-fail-caught",
    Recommended,
    Warning,
    ["bug"],
    "a test calls fail() inside a try whose catch swallows the failure, so the test cannot fail there",
}

/// Whether a caught type takes the exception that `fail()` throws.
fn takes_failure(ty: SyntaxNode<'_>, global: &dyn Fn(&str) -> bool) -> bool {
    let text = String::from_utf8_lossy(ty.text());
    let text = text.trim();
    let last = text.rsplit('\\').next().unwrap_or(text);
    if matches!(last, "AssertionFailedError" | "ExpectationFailedException") {
        return true;
    }
    matches!(last, "Exception" | "Throwable" | "RuntimeException")
        && (text.starts_with('\\') && text.matches('\\').count() == 1 || !text.contains('\\') && global(last))
}

/// Whether a catch clause lets the failure through: it throws, or uses the exception.
fn lets_through(clause: SyntaxNode<'_>) -> bool {
    let Some(block) = clause.child(BLOCK) else { return true };
    // Throwing again, or failing again as `catch (Exception $e) { $this->fail(); }` does,
    // lets the test fail.
    if block.descendants().any(|n| {
        n.kind() == THROW_EXPR
            || matches!(n.kind(), METHOD_CALL | STATIC_CALL)
                && own_call(n)
                    .is_some_and(|name| name.as_str() == "fail" || name.as_str().starts_with("marktest"))
    }) {
        return true;
    }
    let Some(name) = clause.child(VARIABLE).and_then(variable_name) else { return false };
    block.descendants().any(|d| variable_name(d) == Some(name) || d.kind() == VARIABLE_VARIABLE)
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("fail(") || !cx.text_has("catch") {
        return;
    }
    let namespaced = cx.nodes_of(NAMESPACE_DECL).next().is_some();
    let imported: Vec<String> = cx
        .nodes_of(USE_ITEM)
        .map(|u| String::from_utf8_lossy(u.text()).trim().trim_start_matches('\\').to_owned())
        .collect();
    let global = |name: &str| !namespaced || imported.iter().any(|i| i == name);
    let mut found = Vec::new();
    for try_stmt in cx.nodes_of(TRY_STMT) {
        let Some(block) = try_stmt.child(BLOCK) else { continue };
        let Some(fail) = block
            .children()
            .filter_map(statement_call)
            .find(|c| own_call(*c).is_some_and(|n| n.as_str() == "fail"))
        else {
            continue;
        };
        if test_class(try_stmt).is_none() {
            continue;
        }
        let swallowed = try_stmt.children().filter(|c| c.kind() == CATCH_CLAUSE).any(|clause| {
            clause.children().filter(|c| c.kind() == NAMED_TYPE).any(|t| takes_failure(t, &global))
                && !lets_through(clause)
        });
        if swallowed {
            found.push(fail);
        }
    }
    for fail in found {
        cx.report(
            fail,
            "the `catch` below takes the failure that `fail()` throws, so this test cannot fail here",
        )
        .note("catch the expected exception class, or use `expectException()`")
        .emit();
    }
}
