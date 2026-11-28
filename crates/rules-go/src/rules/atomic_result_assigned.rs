use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{AMP, ASSIGN_STMT, EQ, EXPR_LIST, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, same_tokens, unparen};

/// `n = atomic.AddInt64(&n, 1)`: the add is atomic, but the assignment that follows is an
/// ordinary write of `n`, which races with other goroutines that update it and can undo
/// their adds. The call alone already updated `n`.
///
/// The assignment must have one target and the call one of the `Add` functions of
/// `sync/atomic`, whose first argument takes the address of the same variable, written the
/// same way.
pub(crate) struct AtomicResultAssigned(RuleInfo);

impl AtomicResultAssigned {
    pub(crate) fn new() -> Self {
        Self(info(
            "atomic-result-assigned",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "the result of an atomic add is assigned back to the variable it updated, which is not atomic",
        ))
    }
}

impl Default for AtomicResultAssigned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AtomicResultAssigned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT]).imports(&["sync/atomic"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"sync/atomic") {
            return;
        }
        let scopes = Scopes::of(cx);
        for assign in cx.nodes_of(ASSIGN_STMT) {
            if assign.child_token(EQ).is_none() {
                continue;
            }
            let lists: Vec<_> = assign.children().filter(|n| n.kind() == EXPR_LIST).collect();
            let [targets, values] = lists.as_slice() else { continue };
            let (mut targets, mut values) = (targets.children(), values.children().map(unparen));
            let (Some(target), None, Some(call), None) =
                (targets.next(), targets.next(), values.next(), values.next())
            else {
                continue;
            };
            let Some((b"sync/atomic", function)) = called(&scopes, call) else { continue };
            if !function.starts_with(b"Add") {
                continue;
            }
            let Some(address) = arguments(call).first().map(|a| unparen(*a)) else { continue };
            let operand = address
                .first_child()
                .filter(|_| address.kind() == UNARY_EXPR && address.child_token(AMP).is_some());
            if !operand.is_some_and(|o| same_tokens(unparen(o), target)) {
                continue;
            }
            let name = cx.text_of(target).to_owned();
            cx.report(
                assign,
                format!(
                    "assigning the result of `atomic.{}` to `{name}` is not atomic",
                    String::from_utf8_lossy(function)
                ),
            )
            .note("the call already updated the variable; call it as a statement")
            .emit();
        }
    }
}
