use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{ARG_LIST, CLASS_TYPE, NEW_EXPR};

use super::support::calls_named;
use crate::scope::Scopes;
use crate::types::is_class;

/// `new Thread(worker)` and `executor.submit(worker)` with `worker` a `Thread` use it only
/// as a `Runnable`: its `run` is called on another thread, while the `Thread` object
/// itself is never started, so its name, priority, daemon flag and uncaught exception
/// handler have no effect.
///
/// Reported is a variable declared as a `Thread`, or a `new Thread(...)`, passed to the
/// constructor of a `Thread` or to `execute`, `submit` or `schedule`.
pub(crate) struct ThreadAsRunnable(RuleInfo);

impl ThreadAsRunnable {
    pub(crate) fn new() -> Self {
        Self(info(
            "thread-as-runnable",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a Thread object is passed where only a Runnable task is needed",
        ))
    }
}

impl Default for ThreadAsRunnable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThreadAsRunnable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR, tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for new in cx.nodes_of(NEW_EXPR) {
            if new.child(CLASS_TYPE).and_then(crate::decl::simple_name) != Some(b"Thread") {
                continue;
            }
            for arg in new.child(ARG_LIST).into_iter().flat_map(tx0_syntax::SyntaxNode::children) {
                if is_class(&scopes, arg, "java.lang.Thread") {
                    found.push((arg, "a `Thread` is passed as a task; only its `run` is used and the object itself never starts"));
                }
            }
        }
        for (_, call) in calls_named(cx, &["execute", "submit", "schedule"]) {
            if let Some(arg) = call.arguments().next()
                && is_class(&scopes, arg, "java.lang.Thread")
            {
                found.push((arg, "a `Thread` is passed as a task; only its `run` is used and the object itself never starts"));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
