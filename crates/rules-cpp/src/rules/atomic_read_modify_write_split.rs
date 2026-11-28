use tx0_cpp::kind::{ASSIGN_EXPR, EQ, NAME_REF};

use crate::cxx::std_type;
use crate::facts::name_of;
use crate::scope::Scopes;
use crate::syntax::operation;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// For a `std::atomic`, `x = x + 1` loads `x`, adds, and stores: another thread's update
/// between the load and the store is lost. `x += 1`, `++x` and `fetch_add` do the update
/// as one atomic operation.
pub(crate) struct AtomicReadModifyWriteSplit(RuleInfo);

impl AtomicReadModifyWriteSplit {
    pub(crate) fn new() -> Self {
        Self(info(
            "atomic-read-modify-write-split",
            Tier::Default,
            Level::Error,
            &["bug", "concurrency"],
            "an atomic variable is updated with `x = x + ...`, a separate load and store that other threads can interleave",
        ))
    }
}

impl Default for AtomicReadModifyWriteSplit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AtomicReadModifyWriteSplit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("atomic") {
            return;
        }
        let scopes = Scopes::of(cx);
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|o| o.op() == EQ) else { continue };
            let Some(decl) = scopes.decl_of(op.left) else { continue };
            if std_type(cx, decl.specifiers, &["atomic"]).is_none() || !crate::cxx::by_value(&decl) {
                continue;
            }
            let reads = std::iter::once(op.right)
                .chain(op.right.descendants())
                .any(|n| n.kind() == NAME_REF && scopes.decl_of(n) == Some(decl));
            if !reads {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(assign, format!("`{name}` is read and written in two atomic steps"))
                .note("use a compound assignment, `++`, or `fetch_add` and its relatives")
                .emit();
        }
    }
}
