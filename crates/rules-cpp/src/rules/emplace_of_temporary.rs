use crate::cxx::{NamedCall, member_calls, std_name};
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `v.emplace_back(std::make_pair(a, b))` builds the pair first and then moves it into the
/// container, as `push_back` would. Passing the constructor arguments, `v.emplace_back(a, b)`,
/// builds the element where it lives.
pub(crate) struct EmplaceOfTemporary(RuleInfo);

impl EmplaceOfTemporary {
    pub(crate) fn new() -> Self {
        Self(info(
            "emplace-of-temporary",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "`emplace_back` or `emplace` is given a pair or tuple built in place, which constructs a temporary and moves it",
        ))
    }
}

impl Default for EmplaceOfTemporary {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmplaceOfTemporary {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = member_calls(cx, &[b"emplace_back", b"emplace", b"emplace_front"]);
        for call in calls {
            let Some(arguments) = call.arguments() else { continue };
            let [only] = arguments.as_slice() else { continue };
            let Some(inner) = NamedCall::of(unparen(*only)) else { continue };
            let Some(maker) = std_name(cx, inner.callee, &["make_pair", "make_tuple", "pair", "tuple"])
            else {
                continue;
            };
            let method = String::from_utf8_lossy(call.name);
            cx.report(*only, format!("`{method}` gets a temporary from `std::{maker}`"))
                .note("pass the element's constructor arguments directly")
                .emit();
        }
    }
}
