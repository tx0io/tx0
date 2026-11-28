use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `longjmp` jumps back into a function that called `setjmp`, past every function in
/// between, which do not get to free what they hold, and local variables changed since the
/// `setjmp` have unreliable values unless they are `volatile`.
pub(crate) struct SetjmpLongjmp(RuleInfo);

impl SetjmpLongjmp {
    pub(crate) fn new() -> Self {
        Self(info(
            "setjmp-longjmp",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "control is transferred with `setjmp` and `longjmp`",
        ))
    }
}

impl Default for SetjmpLongjmp {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SetjmpLongjmp {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in
            Calls::named(cx, &[b"setjmp", b"longjmp", b"sigsetjmp", b"siglongjmp", b"_setjmp", b"_longjmp"])
        {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(call.callee, format!("`{name}` transfers control past the functions in between"))
                .emit();
        }
    }
}
