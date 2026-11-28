use tx0_c::kind::EXPR_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `chdir(dir);`, `rename(old, new);` or `setvbuf(f, NULL, _IOLBF, 0);` as a statement:
/// the call can fail, and the result is the only sign; the code then goes on as though
/// it had succeeded, working in the wrong directory or on a file that was not moved.
pub(crate) struct IgnoredErrorResult(RuleInfo);

impl IgnoredErrorResult {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-error-result",
            Tier::Strict,
            Level::Warning,
            &["bug", "cwe-252"],
            "the result of a call that reports failure only through it is ignored",
        ))
    }
}

impl Default for IgnoredErrorResult {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredErrorResult {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, NAMES) {
            if call.node.parent().is_none_or(|p| p.kind() != EXPR_STMT) {
                continue;
            }
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(call.node, format!("`{name}` can fail, and its result is ignored")).emit();
        }
    }
}

const NAMES: &[&[u8]] = &[
    b"chdir",
    b"fchdir",
    b"rename",
    b"remove",
    b"setvbuf",
    b"fseek",
    b"fsetpos",
    b"pipe",
    b"dup2",
    b"mkdir",
    b"rmdir",
    b"fsync",
    b"pthread_create",
    b"pthread_join",
    b"setlocale",
    b"fork",
];
