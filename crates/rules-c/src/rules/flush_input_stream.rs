use tx0_c::kind::NAME_REF;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `fflush(stdin)`: the C standard defines `fflush` for output streams only. Some C
/// libraries discard buffered input, others do nothing or fail, so code that relies on it
/// to skip the rest of a line behaves differently from system to system.
pub(crate) struct FlushInputStream(RuleInfo);

impl FlushInputStream {
    pub(crate) fn new() -> Self {
        Self(info(
            "flush-input-stream",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`fflush` is called on `stdin`, which the C standard leaves undefined",
        ))
    }
}

impl Default for FlushInputStream {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FlushInputStream {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["fflush"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"fflush") || scopes.mentions(b"stdin") {
            return;
        }
        for call in Calls::named(cx, &[b"fflush"]) {
            let Some(args) = call.arguments() else { continue };
            let [arg] = args.as_slice() else { continue };
            let arg = unparen(*arg);
            if arg.kind() != NAME_REF || arg.text() != b"stdin" || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(
                call.node,
                "`fflush` is defined for output streams; on `stdin` what it does depends on the C library",
            )
            .note("read and drop the rest of the line to skip input")
            .emit();
        }
    }
}
