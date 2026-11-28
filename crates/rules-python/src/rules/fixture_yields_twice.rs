use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, CLASS_DEF, FUNCTION_DEF, LAMBDA_EXPR, RAISE_STMT, RETURN_STMT, YIELD_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::defs::{nodes_within, own_nodes};
use crate::pytest::fixtures;

use super::info;

/// pytest runs a generator fixture up to its `yield` for setup and resumes it once for
/// teardown. If the teardown reaches another `yield`, pytest fails the test with an error
/// about the fixture. Branches that each yield once, or a `yield` followed by `return`, are
/// fine and not reported.
pub(crate) struct FixtureYieldsTwice(RuleInfo);

impl FixtureYieldsTwice {
    pub(crate) fn new() -> Self {
        Self(info(
            "fixture-yields-twice",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a pytest fixture can reach a second `yield` after the first, which pytest rejects",
        ))
    }
}

impl Default for FixtureYieldsTwice {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FixtureYieldsTwice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for def in fixtures(cx, &mut scopes) {
            let yields: Vec<_> = own_nodes(def).filter(|n| n.kind() == YIELD_EXPR).collect();
            if yields.len() < 2 {
                continue;
            }
            if let Some(second) = yields.iter().find_map(|first| yield_after(*first, def)) {
                cx.report(second, "this fixture can reach a second `yield` after the first").emit();
            }
        }
    }
}

/// The first `yield` that can run after `first` on the same path: one in a statement that
/// follows it in its block or in an enclosing block, unless a `return` or `raise` comes
/// before it.
fn yield_after<'a>(first: SyntaxNode<'a>, def: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    const STOP: [tx0_syntax::SyntaxKind; 3] = [FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR];
    let mut node = first;
    while node != def {
        let parent = node.parent()?;
        if parent.kind() == BLOCK {
            for stmt in parent.children().skip_while(|c| *c != node).skip(1) {
                if stmt.kind() == RETURN_STMT || stmt.kind() == RAISE_STMT {
                    return None;
                }
                if let Some(found) =
                    std::iter::once(stmt).chain(nodes_within(stmt, &STOP)).find(|n| n.kind() == YIELD_EXPR)
                {
                    return Some(found);
                }
            }
        }
        node = parent;
    }
    None
}
