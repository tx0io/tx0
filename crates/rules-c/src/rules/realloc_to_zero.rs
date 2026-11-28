use super::{as_written, info, library_function};
use crate::facts::{Calls, constant};
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `realloc(p, 0)` may free the block and return a null pointer, or return a new block
/// of no usable size, and C23 makes it undefined; code that treats a null result as a
/// failure then frees the block twice. `free(p)` says what is meant.
pub(crate) struct ReallocToZero(RuleInfo);

impl ReallocToZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "realloc-to-zero",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`realloc` is called with a size of zero, whose result the implementation chooses",
        ))
    }
}

impl Default for ReallocToZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReallocToZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"realloc") {
            return;
        }
        for call in Calls::named(cx, &[b"realloc"]) {
            let Some(args) = call.arguments() else { continue };
            if args.len() != 2 || constant(args[1]) != Some(0) || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(
                call.node,
                "`realloc` with size zero may free the block or not, as the implementation chooses",
            )
            .note("call `free` to release the block")
            .emit();
        }
    }
}
