use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::METHOD_DECL;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{calls_named, enclosing_code, name_of, receiver_is};
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// `System.exit` and `Runtime.halt` stop the whole virtual machine, including the threads
/// and the code of every caller, which get no chance to finish or clean up. In a library
/// or a server this takes down far more than the piece of code that called it.
///
/// Calls inside a method named `main` are left alone, since a program's entry point is
/// where its exit status is decided.
pub(crate) struct ProcessExit(RuleInfo);

impl ProcessExit {
    pub(crate) fn new() -> Self {
        Self(info(
            "process-exit",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "the virtual machine is stopped outside a `main` method",
        ))
    }
}

impl Default for ProcessExit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ProcessExit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["exit", "halt"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["exit", "halt"]) {
            let system = call.named("exit") && receiver_is(&scopes, &call, "System");
            let runtime = call
                .receiver
                .and_then(|r| Call::of(unparen(r)))
                .is_some_and(|r| r.named("getRuntime") && receiver_is(&scopes, &r, "Runtime"));
            if !(system || runtime) {
                continue;
            }
            let in_main =
                node.ancestors().filter(|a| a.kind() == METHOD_DECL).any(|m| name_of(m) == Some("main"));
            if !in_main && enclosing_code(node).is_some() {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this call stops the whole virtual machine")
                .note("throwing an exception, or returning a status, lets the caller decide")
                .emit();
        }
    }
}
