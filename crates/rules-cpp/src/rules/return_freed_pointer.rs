use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use tx0_c_rules::paths::{Event, Resource};

/// `free(buf); return buf;` on some path: the caller gets a pointer to memory that is no
/// longer allocated, and whatever it does with it is a use after free.
///
/// ```cpp
/// if (len == 0) {
///     free(out);
///     return out;   // the caller receives freed memory
/// }
/// ```
///
/// The rule follows each function on its paths as `use-after-free` does.
pub(crate) struct ReturnFreedPointer(RuleInfo);

impl ReturnFreedPointer {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-freed-pointer",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-416"],
            "a function returns a pointer to memory it has freed",
        ))
    }
}

impl Default for ReturnFreedPointer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnFreedPointer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        for event in &flow.events(cx).0 {
            if let Event::ReturnReleased { span, name, released, resource: Resource::Memory } = event {
                flow.emit(
                    cx,
                    *span,
                    format!("`{name}` is returned after it was freed"),
                    released.map(|r| (r, "freed here")),
                    "the caller gets memory that is no longer allocated",
                );
            }
        }
    }
}
