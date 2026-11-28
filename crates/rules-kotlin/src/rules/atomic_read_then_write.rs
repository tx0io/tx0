use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `counter.set(counter.get() + 1)` reads and writes in two steps; another thread can update
/// the atomic between them and its update is lost. `incrementAndGet`, `updateAndGet` or
/// `compareAndSet` in a loop do it atomically.
pub(crate) struct AtomicReadThenWrite(RuleInfo);

impl AtomicReadThenWrite {
    pub(crate) fn new() -> Self {
        Self(info(
            "atomic-read-then-write",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "an atomic is set to a value computed from its own `get()`, which loses updates made in between",
        ))
    }
}

impl Default for AtomicReadThenWrite {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AtomicReadThenWrite {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if !matches!(call.name(), Some("set" | "lazySet")) || call.arg_count() != 1 {
                continue;
            }
            let Some(target) = call.receiver() else { continue };
            if !matches!(target.kind(), NAME_REF | DOT_EXPR) {
                continue;
            }
            let Some(value) = call.args().first().copied() else { continue };
            let reads_itself = value.descendants().filter_map(Call::of).any(|c| {
                c.name() == Some("get")
                    && c.arg_count() == 0
                    && c.receiver().is_some_and(|r| same_tokens(r, target))
            });
            if !reads_itself {
                continue;
            }
            cx.report(node, format!("`{}` is read and written in two steps", one_line(target)))
                .note("use `incrementAndGet`, `updateAndGet` or `compareAndSet`")
                .emit();
        }
    }
}
