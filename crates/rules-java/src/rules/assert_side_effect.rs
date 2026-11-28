use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSERT_STMT, ASSIGN_EXPR, METHOD_CALL, MINUS2, PLUS2, POSTFIX_EXPR, PREFIX_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{Call, is_body};

/// `assert queue.remove(item);` removes the item only when assertions are enabled, which
/// they are not by default in production: the program then behaves differently with and
/// without `-ea`. The work belongs before the `assert`, which only checks its result.
///
/// Reported are assignments, `++` and `--`, and calls of methods whose names say they
/// change something (`add`, `remove`, `put`, `poll`, `offer`, `set`, `clear`, `delete`,
/// `create`, `write`, `insert`, `push`, `pop`), in the condition of an `assert`.
/// `assert enabled = true;`, which finds out whether assertions are enabled, is left alone.
pub(crate) struct AssertSideEffect(RuleInfo);

impl AssertSideEffect {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-side-effect",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the condition of an `assert` changes state, which happens only when assertions are enabled",
        ))
    }
}

impl Default for AssertSideEffect {
    fn default() -> Self {
        Self::new()
    }
}

const CHANGING: [&str; 13] = [
    "add", "remove", "put", "poll", "offer", "set", "clear", "delete", "create", "write", "insert", "push",
    "pop",
];

impl Rule for AssertSideEffect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSERT_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(ASSERT_STMT) {
            let Some(condition) = stmt.first_child() else { continue };
            let effect = std::iter::once(condition).chain(condition.descendants()).find(|n| {
                if n.ancestors().take_while(|a| *a != stmt).any(is_body) {
                    return false;
                }
                let kind = n.kind();
                (kind == ASSIGN_EXPR && !detects_assertions(*n))
                    || ((kind == PREFIX_EXPR || kind == POSTFIX_EXPR)
                        && n.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2))
                    || (kind == METHOD_CALL
                        && Call::of(*n).is_some_and(|c| CHANGING.iter().any(|m| c.named(m))))
            });
            let Some(effect) = effect else { continue };
            cx.report(effect, "this runs only when assertions are enabled")
                .label(stmt, "in this `assert`")
                .note("do the work before the `assert` and check only its result")
                .emit();
        }
    }
}

/// Whether an assignment stores `true`, as in `assert enabled = true;`, the usual way to find
/// out whether assertions are enabled.
fn detects_assertions(assign: tx0_syntax::SyntaxNode<'_>) -> bool {
    crate::syntax::operation(assign).is_some_and(|op| op.operator == "=" && op.right.text() == b"true")
}
