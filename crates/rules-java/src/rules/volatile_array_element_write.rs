use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ARRAY_ACCESS, ARRAY_TYPE, CONSTRUCTOR_DECL, INITIALIZER, METHOD_DECL, SYNCHRONIZED_KW, SYNCHRONIZED_STMT,
    VOLATILE_KW,
};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::changed_by;
use super::info;
use crate::scope::{Scopes, VarKind};
use crate::syntax::unparen;

/// `volatile` on an array field makes reads and writes of the reference visible between
/// threads, not those of the elements. `values[i] = x` on a `volatile` array is a plain
/// write: another thread may see the old element for as long as it likes, or a newer
/// element with older contents. Replacing the whole array (copy on write) is what
/// `volatile` covers; elements shared between threads need an `AtomicIntegerArray`,
/// `AtomicReferenceArray`, a lock, or a `VarHandle` with volatile access.
///
/// Reported is an assignment, compound assignment, `++` or `--` of an element of a
/// `volatile` array field declared in this file, outside constructors, initializers and
/// code that holds a lock.
pub(crate) struct VolatileArrayElementWrite(RuleInfo);

impl VolatileArrayElementWrite {
    pub(crate) fn new() -> Self {
        Self(info(
            "volatile-array-element-write",
            Tier::Strict,
            Level::Warning,
            &["bug", "concurrency"],
            "an element of a `volatile` array is written, but `volatile` covers only the reference, so other threads may not see the write",
        ))
    }
}

impl Default for VolatileArrayElementWrite {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VolatileArrayElementWrite {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ARRAY_ACCESS]).tokens(&["volatile"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for access in cx.nodes_of(ARRAY_ACCESS) {
            let Some(parent) = access.parent() else { continue };
            if changed_by(parent).map(unparen) != Some(access) {
                continue;
            }
            let Some(array) = access.first_child() else { continue };
            let Some(var) = scopes.variable_of(array) else { continue };
            let is_array = var.array || var.ty.is_some_and(|t| t.kind() == ARRAY_TYPE);
            if var.kind == VarKind::Field && is_array && var.has_modifier(VOLATILE_KW) && !guarded(access) {
                found.push((parent, var.node));
            }
        }
        for (write, declared) in found {
            cx.report(
                write,
                "this element write is not volatile: `volatile` covers the array reference, not its elements",
            )
            .label(declared, "declared `volatile` here")
            .note("use an `AtomicIntegerArray`, `AtomicReferenceArray` or a lock, or replace the whole array")
            .emit();
        }
    }
}

/// Whether a write runs while the object is being built, in a constructor or initializer,
/// or under a lock, where `synchronized` rather than `volatile` orders it.
fn guarded(node: tx0_syntax::SyntaxNode<'_>) -> bool {
    node.ancestors().any(|a| {
        let kind = a.kind();
        kind == CONSTRUCTOR_DECL
            || kind == INITIALIZER
            || kind == SYNCHRONIZED_STMT
            || (kind == METHOD_DECL && crate::decl::has_modifier(a, SYNCHRONIZED_KW))
    })
}
