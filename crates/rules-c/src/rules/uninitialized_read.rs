use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use crate::paths::Event;

/// `int n; total += n;`: a local variable without an initializer holds an indeterminate
/// value until something is assigned to it, and reading it before is undefined.
///
/// ```c
/// int status;
/// if (fd < 0)
///     goto out;   // jumps over the assignment
/// status = run(fd);
/// out:
/// return status;
/// ```
///
/// The rule follows each function on its paths, keeping apart up to four of them, and
/// reports a read where the variable has no value on every path that reaches it. Reads
/// where it has a value on some paths and none on others are `maybe-uninitialized-read`'s.
/// Only scalar and pointer variables whose address is never taken are followed; arrays,
/// structs and variables of types the file does not show are not. In the file as written,
/// a variable given to something that may be a macro counts as assigned.
pub(crate) struct UninitializedRead(RuleInfo);

impl UninitializedRead {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "uninitialized-read",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-457"],
            "a local variable is read before any value is assigned to it",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for UninitializedRead {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UninitializedRead {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        for event in &flow.events(cx).0 {
            if let Event::Undefined { span, name, always: true } = event {
                let message = format!("`{name}` is read before a value is assigned to it");
                flow.emit(cx, *span, message, None, "");
            }
        }
    }
}
