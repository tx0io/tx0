use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::CONSTRUCTOR_DECL;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{calls_named, enclosing};
use crate::types::{Type, type_of};

/// A thread started in a constructor can run before the constructor has finished: if it
/// reaches the object under construction, through `this` or an inner class, it sees fields
/// not yet set, and a subclass's constructor has not run at all. Starting the thread in a
/// separate method, after construction, avoids that.
pub(crate) struct EarlyThreadStart(RuleInfo);

impl EarlyThreadStart {
    pub(crate) fn new() -> Self {
        Self(info(
            "early-thread-start",
            Tier::Strict,
            Level::Warning,
            &["concurrency"],
            "a constructor starts a thread before the object is fully built",
        ))
    }
}

impl Default for EarlyThreadStart {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EarlyThreadStart {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["start"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (expr, call) in calls_named(cx, &["start"]) {
            let Some(receiver) = call.receiver.filter(|_| call.arg_count() == 0) else { continue };
            if type_of(&scopes, receiver) != Some(Type::Class("java.lang.Thread")) {
                continue;
            }
            if !enclosing(expr).any(|a| a.kind() == CONSTRUCTOR_DECL) {
                continue;
            }
            cx.report(expr, "a thread is started before the constructor has finished")
                .note("start it from a method called after construction")
                .emit();
        }
    }
}
