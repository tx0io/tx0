use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::parts::stored_width;
use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `int now = time(NULL);`: `time_t` is 64 bits on current systems, and a 32-bit integer
/// holds the seconds since 1970 only until January 2038, after which the stored value
/// wraps around.
///
/// The result of the C library's `time` must be stored, without a cast, in a variable
/// whose declaration in the file gives it a type of 32 bits or fewer. Some code takes the
/// time only as a changing number, such as a sequence number, where the truncation is
/// harmless, so the rule is not in the default set.
pub(crate) struct TimeInNarrowInteger(RuleInfo);

impl TimeInNarrowInteger {
    pub(crate) fn new() -> Self {
        Self(info(
            "time-in-narrow-integer",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-197"],
            "the result of `time` is stored in an integer of 32 bits or fewer, which overflows in 2038",
        ))
    }
}

impl Default for TimeInNarrowInteger {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TimeInNarrowInteger {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["time"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"time") {
            return;
        }
        for call in Calls::named(cx, &[b"time"]) {
            if call.arguments().is_none_or(|a| a.len() != 1) {
                continue;
            }
            let Some((width, name)) = stored_width(&scopes, call.node) else { continue };
            if width.long || width.bits > 32 || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(
                call.node,
                format!("`{name}` has {} bits, too few to hold the time after January 2038", width.bits),
            )
            .note("store the result in a `time_t`")
            .emit();
        }
    }
}
