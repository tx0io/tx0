use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use tx0_c_rules::paths::Event;

/// `int len; if (ok) len = n; return len;`: on some path to the read the variable was
/// never assigned, while on others it was. The value read on that path is indeterminate.
///
/// ```cpp
/// int fd;
/// if (path != NULL)
///     fd = open(path, O_RDONLY);
/// return fd;   // indeterminate when path is NULL
/// ```
///
/// The rule follows each function on its paths as `uninitialized-read` does. Paths are
/// kept apart while they are few, so a variable assigned under a condition and read only
/// under the same condition is not reported; past four paths, or where the conditions are
/// not the same values, the rule stays silent rather than guess. Conditions that are tied
/// through other variables, as a `switch` on a kind that a `goto` path never sets, are
/// not followed, so some reports are paths that cannot happen; the rule is in the strict
/// tier.
pub(crate) struct MaybeUninitializedRead(RuleInfo);

impl MaybeUninitializedRead {
    pub(crate) fn new() -> Self {
        Self(info(
            "maybe-uninitialized-read",
            Tier::Strict,
            Level::Warning,
            &["bug", "cwe-457"],
            "a local variable is read where some path to the read never assigned it",
        ))
    }
}

impl Default for MaybeUninitializedRead {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MaybeUninitializedRead {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let scopes = crate::scope::Scopes::of(cx);
        for event in &flow.events(cx).0 {
            if let Event::Undefined { span, name, always: false } = event
                && !flow.uncertain(cx, &scopes, *span)
            {
                let message = format!("`{name}` may be read before a value is assigned to it");
                flow.emit(cx, *span, message, None, "some path to this read never assigns it");
            }
        }
    }
}
