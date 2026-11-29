use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use tx0_c_rules::paths::Event;

/// `if (p == NULL && p->len > 0)`, `if (!p) { log(p->name); }`, or `p = NULL;` followed by
/// `p->next = q` on every path: the pointer is dereferenced where it is NULL on every path
/// that reaches the dereference, which crashes.
///
/// ```cpp
/// if (!entry) {
///     fprintf(stderr, "no entry %s\n", entry->name);   // entry is NULL here
///     return -1;
/// }
/// ```
///
/// The rule follows each function on its paths, keeping apart up to four of them. A
/// pointer is NULL by the constant `NULL` or `0`, or by the test that took the path, and
/// is reported only where it is NULL on all the paths that get there. Local variables and
/// parameters are followed as SSA values; a variable whose address is taken is not.
/// Functions with constructs the lowering does not understand are skipped.
pub(crate) struct NullDereference(RuleInfo);

impl NullDereference {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "null-dereference",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-476"],
            "a pointer is dereferenced where it is NULL on every path",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for NullDereference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullDereference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        for event in &flow.events(cx).0 {
            if let Event::NullDeref { span, name, always: true } = event {
                flow.emit(
                    cx,
                    *span,
                    format!("`{name}` is dereferenced where it is NULL"),
                    None,
                    "it is NULL on every path that reaches this point",
                );
            }
        }
    }
}
