use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARG_LIST, CLASS_TYPE, LITERAL, METHOD_CALL, NEW_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::names_type;
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};
use crate::types::names_class;

/// `new ScheduledThreadPoolExecutor(0)` or `Executors.newScheduledThreadPool(0)` makes a
/// scheduled pool with no core threads. Such a pool never keeps a thread around for its
/// delayed tasks, and depending on the runtime they run late, busy-wait or not at all. A
/// scheduled pool needs at least one core thread.
pub(crate) struct ZeroCoreThreads(RuleInfo);

impl ZeroCoreThreads {
    pub(crate) fn new() -> Self {
        Self(info(
            "zero-core-threads",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "a scheduled executor is built with a core pool size of 0, so its delayed tasks lack a thread",
        ))
    }
}

impl Default for ZeroCoreThreads {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ZeroCoreThreads {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for new in cx.nodes_of(NEW_EXPR) {
            let scheduled = new
                .child(CLASS_TYPE)
                .is_some_and(|t| names_type(&scopes, t, "java.util.concurrent.ScheduledThreadPoolExecutor"));
            if scheduled && let Some(arg) = new.child(ARG_LIST).and_then(|a| a.children().next()) {
                found.push(arg);
            }
        }
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            let executors =
                call.receiver.is_some_and(|r| names_class(&scopes, r, "java.util.concurrent.Executors"));
            if executors
                && call.named("newScheduledThreadPool")
                && let Some(arg) = call.arguments().next()
            {
                found.push(arg);
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for arg in found {
            if is_zero(arg) {
                cx.report(arg, "the scheduled pool has no core threads")
                    .note("its delayed tasks need at least one core thread to run on time")
                    .emit();
            }
        }
    }
}

fn is_zero(arg: SyntaxNode<'_>) -> bool {
    let arg = unparen(arg);
    arg.kind() == LITERAL && arg.text() == b"0"
}
