use super::{as_written, info, library_function};
use crate::facts::{Calls, constant};
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `umask(0)`: every file created afterwards with mode 0666 or 0777 is writable by every
/// user, unless each call to `open`, `mkdir` or `fopen` restricts it itself.
pub(crate) struct UmaskZero(RuleInfo);

impl UmaskZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "umask-zero",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-732"],
            "the file mode creation mask is cleared with `umask(0)`, so files are created with every permission they ask for",
        ))
    }
}

impl Default for UmaskZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UmaskZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"umask") {
            return;
        }
        for call in Calls::named(cx, &[b"umask"]) {
            let Some(args) = call.arguments() else { continue };
            if args.len() != 1 || constant(args[0]) != Some(0) || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(call.node, "`umask(0)` lets files be created writable by every user").emit();
        }
    }
}
