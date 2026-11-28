use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// The threads of an executor from `Executors.newFixedThreadPool` and its kind run until the
/// executor is shut down. One created in a function and dropped without `shutdown()` or
/// `close()` keeps its threads, and can keep the program from exiting.
pub(crate) struct ExecutorNotShutDown(RuleInfo);

impl ExecutorNotShutDown {
    pub(crate) fn new() -> Self {
        Self(info(
            "executor-never-shut-down",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency", "resource"],
            "a local thread pool is created and never shut down, so its threads outlive the function",
        ))
    }
}

impl Default for ExecutorNotShutDown {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExecutorNotShutDown {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for decl in cx.nodes_of(PROPERTY_DECL) {
            if !is_local(decl) {
                continue;
            }
            let Some(call) = initializer(decl).map(unparen).and_then(Call::of) else { continue };
            let Some(name) = call.name() else { continue };
            let pool = matches!(
                name,
                "newFixedThreadPool"
                    | "newCachedThreadPool"
                    | "newSingleThreadExecutor"
                    | "newScheduledThreadPool"
                    | "newWorkStealingPool"
                    | "newVirtualThreadPerTaskExecutor"
            );
            if !pool || call.receiver().is_none_or(|r| !names(r, "Executors")) {
                continue;
            }
            let Some(var) = scopes.declared_by(decl) else { continue };
            // Any use other than a member call may hand the executor to code that shuts it down.
            let released = var.reads.iter().any(|read| {
                let read = scopes.node(*read);
                let member = read.parent().filter(|p| p.kind() == DOT_EXPR || p.kind() == SAFE_EXPR);
                match member.and_then(tx0_syntax::SyntaxNode::parent).and_then(Call::of) {
                    Some(c)
                        if member.is_some_and(|m| m.first_child().is_some_and(|f| f.id() == read.id())) =>
                    {
                        matches!(
                            c.name(),
                            Some("shutdown" | "shutdownNow" | "close" | "use" | "awaitTermination")
                        )
                    }
                    _ => true,
                }
            });
            if released {
                continue;
            }
            let at = decl.child(NAME).unwrap_or(decl);
            cx.report(at, format!("the executor `{}` is never shut down", text(at)))
                .note("call `shutdown()` when done, or use it with `use { }`")
                .emit();
        }
    }
}
