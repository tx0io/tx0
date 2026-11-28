use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, constant};
use crate::scope::Scopes;

/// `memset(buf, 1000, n)` or `memset(a, 0x1234, n)`: `memset` converts the value to
/// `unsigned char` and fills every byte with it, so only the lowest byte is used. Filling
/// an array of wider elements with a value takes a loop.
///
/// The value must be a constant written with literals, larger than 255 or smaller than
/// -128.
pub(crate) struct MemsetValueTruncated(RuleInfo);

impl MemsetValueTruncated {
    pub(crate) fn new() -> Self {
        Self(info(
            "memset-value-truncated",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`memset` is given a fill value that does not fit in a byte",
        ))
    }
}

impl Default for MemsetValueTruncated {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MemsetValueTruncated {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["memset"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"memset") {
            return;
        }
        for call in Calls::named(cx, &[b"memset"]) {
            let Some(args) = call.arguments() else { continue };
            let Some(value) = args.get(1).and_then(|v| constant(*v)) else { continue };
            if (-128..=255).contains(&value) || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(args[1], format!("`memset` fills bytes, so only the lowest byte of {value} is used"))
                .emit();
        }
    }
}
