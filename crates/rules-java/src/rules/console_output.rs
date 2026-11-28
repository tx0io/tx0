use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{FIELD_ACCESS, METHOD_DECL};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{calls_named, name_of};
use crate::scope::Scopes;
use crate::types::names_class;

/// `System.out.println` and `System.err.println` in application code write where nobody
/// may look, cannot be turned up or down, and carry no time, level or source. A logger
/// does all of that.
///
/// Calls inside a method named `main` are left alone, since a program's entry point may
/// well talk to its console.
pub(crate) struct ConsoleOutput(RuleInfo);

impl ConsoleOutput {
    pub(crate) fn new() -> Self {
        Self(info(
            "console-output",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "output is written to standard output or standard error directly",
        ))
    }
}

impl Default for ConsoleOutput {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConsoleOutput {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL])
            .tokens(&["println", "print", "printf", "format", "write"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["println", "print", "printf", "format", "write"]) {
            let Some(stream) = call.receiver.filter(|r| r.kind() == FIELD_ACCESS) else { continue };
            let Some(name) = stream.last_token() else { continue };
            if name.text() != b"out" && name.text() != b"err" {
                continue;
            }
            let Some(system) = stream.first_child() else { continue };
            if !names_class(&scopes, system, "java.lang.System") {
                continue;
            }
            let in_main =
                node.ancestors().filter(|a| a.kind() == METHOD_DECL).any(|m| name_of(m) == Some("main"));
            if !in_main {
                found.push((node, String::from_utf8_lossy(name.text()).into_owned()));
            }
        }
        for (node, stream) in found {
            cx.report(node, format!("this writes to `System.{stream}` directly"))
                .note("a logger can be configured, filtered and routed")
                .emit();
        }
    }
}
