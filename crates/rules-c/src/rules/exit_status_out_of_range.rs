use tx0_c::kind::RETURN_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info, library_function};
use crate::facts::{Calls, constant};
use crate::scope::Scopes;

/// `exit(-1)` or `return 256;` from `main`: only the low eight bits of the status reach
/// the parent process, so -1 arrives as 255 and 256 as 0, success. `EXIT_FAILURE` or a
/// value from 1 to 255 arrives as written.
pub(crate) struct ExitStatusOutOfRange(RuleInfo);

impl ExitStatusOutOfRange {
    pub(crate) fn new() -> Self {
        Self(info(
            "exit-status-out-of-range",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "the program exits with a negative status or one above 255, which the system truncates",
        ))
    }
}

impl Default for ExitStatusOutOfRange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExitStatusOutOfRange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in Calls::named(cx, &[b"exit", b"_exit", b"_Exit"]) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            if let Some(value) = args.first().and_then(|a| constant(*a))
                && !(0..=255).contains(&value)
            {
                found.push((args[0], value));
            }
        }
        for stmt in cx.nodes_of(RETURN_STMT) {
            let Some(function) = crate::facts::function_of(stmt) else { continue };
            if super::defined_name(function).is_none_or(|(n, _)| n != "main") {
                continue;
            }
            let Some(value) = stmt.first_child() else { continue };
            if let Some(v) = constant(value)
                && !(0..=255).contains(&v)
            {
                found.push((value, v));
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        for (node, value) in found {
            let arrives = value.rem_euclid(256);
            cx.report(node, format!("the exit status {value} arrives as {arrives}")).emit();
        }
    }
}
