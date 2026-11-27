use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::FOREACH_STMT;

use crate::syntax::unparen;

/// `for (x : items) a(x); for (x : items) b(x);` walks the collection twice. When the two
/// bodies do not depend on each other's results, one loop does both.
///
/// Reported is a `for` loop over a simple name that directly follows a `for` loop over the
/// same name in the same block.
pub(crate) struct RepeatedLoopOverCollection(RuleInfo);

impl RepeatedLoopOverCollection {
    pub(crate) fn new() -> Self {
        Self(info(
            "repeated-loop-over-collection",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "two loops in a row walk the same collection, where one loop could do the work of both",
        ))
    }
}

impl Default for RepeatedLoopOverCollection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedLoopOverCollection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOREACH_STMT) {
            let Some(next) = stmt.next_sibling().filter(|n| n.kind() == FOREACH_STMT) else { continue };

            if let (Some(a), Some(b)) = (iterable(stmt), iterable(next))
                && a.text() == b.text()
            {
                found.push(next);
            }
        }
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            super::facts::report_token(cx, keyword, "the loop before already walks this collection");
        }
    }
}

/// The collection a `for` loop walks, when it is a simple name.
fn iterable(stmt: tx0_syntax::SyntaxNode<'_>) -> Option<tx0_syntax::SyntaxNode<'_>> {
    stmt.children().nth(1).map(unparen).filter(|i| i.kind() == tx0_java::kind::NAME_REF)
}
