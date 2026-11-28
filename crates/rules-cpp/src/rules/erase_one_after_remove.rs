use crate::cxx::{NamedCall, member_calls, std_name, text};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `v.erase(std::remove(v.begin(), v.end(), x));` erases the single element at the position
/// `std::remove` returns. The range to erase ends at `v.end()`, which must be passed as the
/// second argument.
pub(crate) struct EraseOneAfterRemove(RuleInfo);

impl EraseOneAfterRemove {
    pub(crate) fn new() -> Self {
        Self(info(
            "erase-one-after-remove",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`erase` is given only the result of `std::remove`, so it erases one element instead of the removed ones",
        ))
    }
}

impl Default for EraseOneAfterRemove {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EraseOneAfterRemove {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in member_calls(cx, &[b"erase"]) {
            let Some(arguments) = call.arguments() else { continue };
            let [only] = arguments.as_slice() else { continue };
            let Some(inner) = NamedCall::of(*only) else { continue };
            let Some(name) = std_name(cx, inner.callee, &["remove", "remove_if", "unique"]) else { continue };
            let object = text(cx, call.object);
            cx.report(
                call.call,
                format!("this erases only the first element after the result of `std::{name}`"),
            )
            .note(format!("pass the end as well: `{object}.erase(std::{name}(...), {object}.end())`"))
            .emit();
        }
    }
}
