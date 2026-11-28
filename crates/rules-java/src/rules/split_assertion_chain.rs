use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::EXPR_STMT;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, may_vary, same_tokens, unparen};

/// `assertThat(name).startsWith("a"); assertThat(name).endsWith("z");` evaluates the value
/// twice and spreads one check over two statements. `AssertJ` chains:
/// `assertThat(name).startsWith("a").endsWith("z")`.
///
/// Reported is an expression statement that starts with `assertThat` of the same simple
/// expression as the statement right before it.
pub(crate) struct SplitAssertionChain(RuleInfo);

impl SplitAssertionChain {
    pub(crate) fn new() -> Self {
        Self(info(
            "split-assertion-chain",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "consecutive AssertJ statements assert on the same value, where one chain would hold both checks",
        ))
    }
}

impl Default for SplitAssertionChain {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SplitAssertionChain {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(next) = stmt.next_sibling().filter(|n| n.kind() == EXPR_STMT) else { continue };
            let (Some(a), Some(b)) = (actual(stmt), actual(next)) else { continue };
            if same_tokens(a, b) && !may_vary(a) {
                found.push(next);
            }
        }
        for stmt in found {
            cx.report(stmt, "this asserts on the same value as the statement before; one chain would do")
                .emit();
        }
    }
}

/// The value an `AssertJ` statement asserts on: the argument of the `assertThat` its chain
/// starts at.
fn actual(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut current = stmt.first_child().map(unparen)?;
    loop {
        let call = Call::of(current)?;
        if call.named("assertThat") && call.receiver.is_none() {
            return (call.arg_count() == 1).then(|| call.arguments().next()).flatten();
        }
        current = call.receiver.map(unparen)?;
    }
}
