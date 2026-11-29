use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use tx0_c_rules::paths::{Event, Resource};

/// `fclose(f);` and later `fclose(f);` again on some path: the second call closes a stream
/// that no longer exists, which is undefined and may close a stream opened since in its
/// place. The same holds for `pclose` and `closedir`.
///
/// ```cpp
/// fclose(out);
/// if (failed) {
///     fclose(out);   // closed above
///     return -1;
/// }
/// ```
///
/// The rule follows each function on its paths as `double-free` does.
pub(crate) struct DoubleClose(RuleInfo);

impl DoubleClose {
    pub(crate) fn new() -> Self {
        Self(info(
            "double-close",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-1341"],
            "a stream or directory is closed twice",
        ))
    }
}

impl Default for DoubleClose {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubleClose {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        for event in &flow.events(cx).0 {
            if let Event::ReleasedTwice { span, name, first, resource, callee } = event
                && *resource != Resource::Memory
            {
                flow.emit(
                    cx,
                    *span,
                    format!("`{name}` is closed a second time with `{callee}`"),
                    first.map(|r| (r, "closed here before")),
                    "after the first close the stream no longer exists",
                );
            }
        }
    }
}
