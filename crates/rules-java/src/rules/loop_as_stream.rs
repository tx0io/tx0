use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{BLOCK, ELSE_KW, EXPR_STMT, FOREACH_STMT, IF_STMT};
use tx0_syntax::SyntaxNode;

use crate::syntax::Call;

/// `for (x : items) if (p(x)) out.add(f(x));` is a filter, a map and a collect written as a
/// loop. A stream says which of the three each part is.
///
/// Reported is a `for` loop over a collection whose body is only an `add` to another
/// collection, possibly under an `if` without `else`.
pub(crate) struct LoopAsStream(RuleInfo);

impl LoopAsStream {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-as-stream",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a loop only filters and maps elements into another collection, which a stream pipeline states directly",
        ))
    }
}

impl Default for LoopAsStream {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopAsStream {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOREACH_STMT) {
            let Some(body) = stmt.children().last() else { continue };
            let Some(mut inner) = single(body) else { continue };
            if inner.kind() == IF_STMT {
                if inner.child_token(ELSE_KW).is_some() {
                    continue;
                }
                let Some(then) = inner.children().nth(1).and_then(single) else { continue };
                inner = then;
            }
            let adds = inner.kind() == EXPR_STMT
                && inner.first_child().and_then(Call::of).is_some_and(|c| {
                    c.named("add")
                        && c.arg_count() == 1
                        && c.receiver.is_some_and(|r| r.kind() == tx0_java::kind::NAME_REF)
                });
            if adds {
                found.push(stmt);
            }
        }
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            super::facts::report_token(
                cx,
                keyword,
                "this loop filters and maps into a collection, as a stream would",
            );
        }
    }
}

/// The one statement of a block, or the statement itself.
fn single(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if stmt.kind() != BLOCK {
        return Some(stmt);
    }
    let mut items = stmt.children();
    match (items.next(), items.next()) {
        (Some(s), None) => Some(s),
        _ => None,
    }
}
