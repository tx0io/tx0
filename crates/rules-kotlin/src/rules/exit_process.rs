use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `exitProcess(1)` or `System.exit(1)` deep in the code ends the whole program: callers cannot
/// recover, finally blocks do not run, and in a server or a test it takes everything down.
/// Throwing and deciding in `main` keeps the decision in one place.
pub(crate) struct ExitProcess(RuleInfo);

impl ExitProcess {
    pub(crate) fn new() -> Self {
        Self(info(
            "exit-outside-main",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "the process is ended outside `main`, which skips the caller's cleanup",
        ))
    }
}

impl Default for ExitProcess {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExitProcess {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let exits = match call.name() {
                Some("exitProcess") => call.receiver().is_none(),
                Some("exit") => call.receiver().is_some_and(|r| names(r, "System")),
                Some("halt") => {
                    call.receiver().is_some_and(|r| r.kind() == CALL_EXPR && text(r).contains("getRuntime"))
                }
                _ => false,
            };
            if !exits {
                continue;
            }
            let in_main = node
                .ancestors()
                .filter(|a| a.kind() == FUN_DECL)
                .last()
                .is_some_and(|f| f.child(NAME).is_some_and(|n| n.text() == b"main"));
            if in_main {
                continue;
            }
            cx.report(call.callee, format!("`{}` ends the process outside `main`", one_line(call.callee)))
                .emit();
        }
    }
}
