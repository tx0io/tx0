use super::{as_written, info, library_function};
use crate::facts::{Calls, constant};
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `malloc(0)` returns either a null pointer or a unique pointer to no usable memory,
/// as the implementation chooses; code that checks the result for null then reports a
/// failure on some systems, and any write through the pointer is out of bounds.
pub(crate) struct AllocationOfZeroBytes(RuleInfo);

impl AllocationOfZeroBytes {
    pub(crate) fn new() -> Self {
        Self(info(
            "allocation-of-zero-bytes",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`malloc` or `calloc` is asked for zero bytes, and may return a null pointer or a block that must not be used",
        ))
    }
}

impl Default for AllocationOfZeroBytes {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AllocationOfZeroBytes {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"malloc", b"calloc"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            if !args.iter().any(|a| constant(*a) == Some(0)) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(call.node, format!("`{name}` is asked for zero bytes")).emit();
        }
    }
}
