use tx0_cpp::kind::{DECLARATION, DO_STMT, FOR_STMT, INIT_DECLARATOR, WHILE_STMT};

use crate::cxx::{member_calls, std_type, text};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `cv.wait(lock)` may return without a notification, and a notification sent before the wait
/// is lost. The form with a predicate, `cv.wait(lock, [&] { return ready; })`, rechecks the
/// condition; a plain `wait` belongs in a loop that does the same. Waits inside a loop are
/// left alone.
pub(crate) struct ConditionWaitWithoutPredicate(RuleInfo);

impl ConditionWaitWithoutPredicate {
    pub(crate) fn new() -> Self {
        Self(info(
            "condition-wait-without-predicate",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a condition variable is waited on without a predicate or loop, so spurious and missed wake-ups go unnoticed",
        ))
    }
}

impl Default for ConditionWaitWithoutPredicate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConditionWaitWithoutPredicate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = member_calls(cx, &[b"wait"]);
        if calls.is_empty() {
            return;
        }
        let mut names: Vec<&[u8]> = Vec::new();
        for declaration in cx.nodes_of(DECLARATION) {
            if std_type(
                cx,
                declaration.child(tx0_cpp::kind::SPECIFIERS),
                &["condition_variable", "condition_variable_any"],
            )
            .is_none()
            {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                if let Some(name) = init.first_child().and_then(crate::syntax::declarator_name) {
                    names.push(name.text());
                }
            }
        }
        for call in calls {
            let Some(arguments) = call.arguments() else { continue };
            let object = call.object.text();
            let declared = names.contains(&object);
            let in_loop = call
                .call
                .ancestors()
                .take_while(|a| {
                    a.kind() != tx0_cpp::kind::FUNCTION_DEF && a.kind() != tx0_cpp::kind::LAMBDA_EXPR
                })
                .any(|a| [WHILE_STMT, DO_STMT, FOR_STMT].contains(&a.kind()));
            if arguments.len() != 1 || !declared || in_loop {
                continue;
            }
            let written = text(cx, call.object);
            cx.report(call.call, format!("`{written}.wait` has no predicate and is not in a loop"))
                .note("pass a predicate, as in `cv.wait(lock, [&] { return ready; })`")
                .emit();
        }
    }
}
