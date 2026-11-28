use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_TYPE, NEW_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::names_type;
use crate::scope::Scopes;
use crate::strings::built_at_run_time;
use crate::syntax::{Call, calls_named};
use crate::types::{is_class, names_class};

/// `Runtime.getRuntime().exec("convert " + name)` builds an operating system command from
/// a string that is put together at run time. When a part comes from outside, a name with
/// spaces or shell syntax in it changes the command: arguments are split differently, or,
/// with a shell, other commands run (CWE-78). Passing the program and each argument as
/// separate elements of an array or list keeps every value one argument.
///
/// Reported are calls of `exec` on a `Runtime` and `new ProcessBuilder(...)` whose command
/// is a concatenation with a part that is not a constant, or a `String.format`, also as an
/// element of the `List.of` or `Arrays.asList` given to `ProcessBuilder`.
pub(crate) struct CommandFromStrings(RuleInfo);

impl CommandFromStrings {
    pub(crate) fn new() -> Self {
        Self(info(
            "command-from-strings",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-78"],
            "an operating system command is built by joining strings at run time",
        ))
    }
}

impl Default for CommandFromStrings {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommandFromStrings {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL, NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (_, call) in calls_named(cx, &["exec"]) {
            let Some(receiver) = call.receiver.filter(|_| call.named("exec")) else { continue };
            let runtime = is_class(&scopes, receiver, "java.lang.Runtime")
                || Call::of(receiver).is_some_and(|c| {
                    c.named("getRuntime")
                        && c.receiver.is_some_and(|r| names_class(&scopes, r, "java.lang.Runtime"))
                });
            if let (true, Some(command)) = (runtime, call.arguments().next()) {
                found.push(command);
            }
        }
        for new in cx.nodes_of(NEW_EXPR) {
            let builder =
                new.child(CLASS_TYPE).is_some_and(|t| names_type(&scopes, t, "java.lang.ProcessBuilder"));
            if !builder {
                continue;
            }
            let Some(args) = new.child(tx0_java::kind::ARG_LIST) else { continue };
            for arg in args.children() {
                match Call::of(arg).filter(|c| c.named("of") || c.named("asList")) {
                    Some(list) => found.extend(list.arguments()),
                    None => found.push(arg),
                }
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for command in found {
            if !built_at_run_time(&scopes, command) {
                continue;
            }
            cx.report(command, "the command is put together from strings at run time")
                .note("pass the program and each argument as separate elements, so that no value can change the command")
                .emit();
        }
    }
}
