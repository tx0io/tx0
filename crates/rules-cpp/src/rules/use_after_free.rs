use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use tx0_c_rules::paths::{Event, Resource};

/// `delete p;` or `free(p);` and then `p->next`, `p->f()`, `*p` or `strlen(p)` on some
/// path: the memory is read or written after it was given back, while the allocator may
/// already have handed it out again.
///
/// ```cpp
/// free(node);
/// if (verbose)
///     log_line("dropped");
/// next = node->next; // node was freed above
/// ```
///
/// The rule follows each function on its paths, keeping apart up to four of them, so a
/// pointer freed on one path and used on another that cannot follow it is not reported:
/// `if (err) free(p); ... if (!err) use(p);` is fine as long as `err` is not changed in
/// between. A use is a dereference of the pointer itself, or passing it to a function of
/// the C library that reads what it points to, such as `strlen`, `memcpy` or `fprintf`.
/// Only local variables and parameters are followed, as SSA values, so a pointer that is
/// assigned anew after the call, or whose address is taken, is not reported. Where the
/// file has a translation-unit view, the function is followed after macro expansion.
/// Functions with constructs the lowering does not understand are skipped.
pub(crate) struct UseAfterFree(RuleInfo);

impl UseAfterFree {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "use-after-free",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-416"],
            "memory is used through a pointer after the pointer was freed",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for UseAfterFree {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UseAfterFree {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        for event in &flow.events(cx).0 {
            if let Event::UseReleased { span, name, released, resource: Resource::Memory } = event {
                flow.emit(
                    cx,
                    *span,
                    format!("`{name}` is used after it was freed"),
                    released.map(|r| (r, "freed here")),
                    "the memory may already belong to another allocation",
                );
            }
        }
    }
}
