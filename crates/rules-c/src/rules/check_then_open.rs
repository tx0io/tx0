use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, function_of};
use crate::scope::Scopes;
use crate::syntax::{Call, may_vary, same_tokens};

/// `if (access(path, W_OK) == 0) f = fopen(path, "w");`: between the check and the open,
/// another process can replace the file with a link to one the program should not touch.
/// Opening the file and checking what was opened, with the program's own permissions,
/// leaves no gap.
///
/// The open must come later in the same function with the same path, written the same
/// way and without side effects.
pub(crate) struct CheckThenOpen(RuleInfo);

impl CheckThenOpen {
    pub(crate) fn new() -> Self {
        Self(info(
            "check-then-open",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-367"],
            "a file is checked with `access` and opened by name afterwards, so it may have changed in between",
        ))
    }
}

impl Default for CheckThenOpen {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CheckThenOpen {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["access"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"access"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let Some(path) = args.first().copied().filter(|p| !may_vary(*p)) else { continue };
            if crate::syntax::literal_string(path).is_some() {
                continue;
            }
            let Some(function) = function_of(call.node) else { continue };
            let end = call.node.text_range().end;
            let opened = function.descendants().filter_map(Call::of).find(|c| {
                [&b"open"[..], b"fopen", b"creat", b"openat"].contains(&c.name())
                    && c.node.text_range().start >= end
                    && c.arguments().and_then(|a| a.first().copied()).is_some_and(|p| same_tokens(p, path))
            });
            let Some(opened) = opened else { continue };
            if !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(
                call.callee,
                "the file is checked here and opened by name later, so it may have changed",
            )
            .label(opened.node, "opened here")
            .note("open the file first and check what was opened")
            .emit();
        }
    }
}
