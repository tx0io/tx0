use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use crate::paths::{Event, Resource};

/// `p = malloc(n); if (len > max) return -1;`: on some path the function returns while the
/// memory it allocated is still held only by a local variable, and the only pointer to it
/// is gone with the variable.
///
/// ```c
/// char *buf = malloc(size);
/// if (buf == NULL)
///     return -1;
/// if (read_all(fd, buf, size) < 0)
///     return -1;      // buf is not freed on this path
/// ```
///
/// The rule follows each function on its paths, keeping apart up to four of them. An
/// allocation by `malloc`, `calloc`, `realloc`, `strdup` or `strndup` is held until it is
/// freed or given away: stored anywhere, returned, passed to a function that is not a
/// function of the C library known to leave its arguments alone, or used to compute
/// another pointer, as `p + 1` and `&p->list` do. A path on which the allocation failed,
/// as a test for NULL shows, holds nothing. `main` is left alone, since what it holds is
/// released when the program ends. Each allocation is reported once per function, at the
/// first return that loses it.
pub(crate) struct LeakOnEarlyReturn(RuleInfo);

impl LeakOnEarlyReturn {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "leak-on-early-return",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-401"],
            "a function returns without freeing memory it allocated and still holds only in a local variable",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for LeakOnEarlyReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LeakOnEarlyReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let scopes = crate::scope::Scopes::of(cx);
        for event in &flow.events(cx).0 {
            if let Event::Leak { span, name, allocated, resource: Resource::Memory, at_end } = event {
                if flow.in_main(cx, *span) || flow.uncertain(cx, &scopes, *span) {
                    continue;
                }
                let message = if *at_end {
                    format!("the function ends without freeing `{name}`")
                } else {
                    format!("this returns without freeing `{name}`")
                };
                flow.emit(
                    cx,
                    *span,
                    message,
                    allocated.map(|a| (a, "allocated here")),
                    "the only pointer to the memory is lost when the function returns",
                );
            }
        }
    }
}
