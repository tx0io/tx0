use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use crate::paths::{Event, Resource};

/// `free(p);` and later `free(p);` again on some path, with nothing in between that gives
/// `p` a new value: the second call frees memory that is already free, which corrupts the
/// heap.
///
/// ```c
/// free(buf);
/// if (retry)
///     goto again;   // `again:` frees `buf` once more
/// ```
///
/// The rule follows each function on its paths, as `use-after-free` does: only local
/// variables and parameters, as SSA values, so a pointer assigned anew or whose address is
/// taken is not reported, and paths that cannot follow one another are kept apart.
/// Functions with constructs the lowering does not understand are skipped.
pub(crate) struct DoubleFree(RuleInfo);

impl DoubleFree {
    pub(crate) fn new() -> Self {
        let mut info =
            info("double-free", Tier::Default, Level::Warning, &["bug", "cwe-415"], "memory is freed twice");
        info.version = 2;
        Self(info)
    }
}

impl Default for DoubleFree {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubleFree {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        for event in &flow.events(cx).0 {
            if let Event::ReleasedTwice { span, name, first, resource: Resource::Memory, .. } = event {
                flow.emit(
                    cx,
                    *span,
                    format!("`{name}` is freed a second time"),
                    first.map(|r| (r, "freed here before")),
                    "freeing memory twice corrupts the heap",
                );
            }
        }
    }
}
