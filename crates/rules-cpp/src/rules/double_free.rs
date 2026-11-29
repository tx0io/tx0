use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use tx0_c_rules::paths::{Event, Resource};

/// `delete p;` or `free(p);` and later the same again on some path, with nothing in
/// between that gives `p` a new value: the memory is released twice, which corrupts the
/// heap.
///
/// ```cpp
/// delete node;
/// if (retry)
///     goto again;   // `again:` deletes `node` once more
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
            if let Event::ReleasedTwice { span, name, first, resource: Resource::Memory, callee } = event {
                let (done, label) = if callee.starts_with("operator delete") {
                    ("deleted", "deleted here before")
                } else {
                    ("freed", "freed here before")
                };
                flow.emit(
                    cx,
                    *span,
                    format!("`{name}` is {done} a second time"),
                    first.map(|r| (r, label)),
                    "freeing memory twice corrupts the heap",
                );
            }
        }
    }
}
