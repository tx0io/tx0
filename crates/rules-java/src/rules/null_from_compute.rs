use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, LAMBDA_EXPR, LITERAL, NULL_KW, RETURN_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{calls_named, is_body, unparen};

/// `cache.computeIfAbsent(key, k -> null)` does not store `null`: a mapping function that
/// returns `null` means "no value", so nothing is added, and `computeIfPresent` with a
/// function that returns `null` removes the entry. Code that expects the key to be present
/// afterwards is wrong; `put` stores a value, and `remove` removes on purpose.
///
/// Reported are lambdas passed as the mapping function of `computeIfAbsent`,
/// `computeIfPresent`, `compute` or `merge` whose result is the literal `null`, always or
/// in one of their `return` statements.
pub(crate) struct NullFromCompute(RuleInfo);

impl NullFromCompute {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-from-compute",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a map's mapping function returns `null`, which stores nothing or removes the entry",
        ))
    }
}

impl Default for NullFromCompute {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullFromCompute {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&[
            "computeIfAbsent",
            "computeIfPresent",
            "compute",
            "merge",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (_, call) in calls_named(cx, &["computeIfAbsent", "computeIfPresent", "compute", "merge"]) {
            if call.receiver.is_none() {
                continue;
            }
            let Some(lambda) = call.arguments().last().map(unparen).filter(|l| l.kind() == LAMBDA_EXPR)
            else {
                continue;
            };
            let Some(null) = returned_null(lambda) else { continue };
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            let effect = if name == "computeIfAbsent" { "stores nothing" } else { "removes the entry" };
            cx.report(null, format!("returning `null` from the function of `{name}` {effect}"))
                .note("store a value with `put`, or remove the entry with `remove`")
                .emit();
        }
    }
}

/// The `null` a lambda returns, as its expression body or in a `return` of its block.
fn returned_null(lambda: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let body = lambda.children().last()?;
    if body.kind() == BLOCK {
        return body.descendants().filter(|n| n.kind() == RETURN_STMT).find_map(|r| {
            let inside = r.ancestors().take_while(|a| *a != lambda).any(is_body);
            r.first_child().map(unparen).filter(|v| !inside && is_null(*v))
        });
    }
    let body = unparen(body);
    is_null(body).then_some(body)
}

fn is_null(expr: SyntaxNode<'_>) -> bool {
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == NULL_KW)
}
