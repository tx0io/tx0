use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ASSIGN_EXPR, CLASS_LITERAL, METHOD_DECL, STATIC_KW, SYNCHRONIZED_STMT};

use crate::scope::{Scopes, VarKind};

/// A `synchronized` block on a static field or a class literal is one lock for every
/// instance. Using it to guard the fields of one instance makes all instances queue behind
/// each other; a lock per instance protects the same state without that.
///
/// Reported is an assignment to a field of `this` inside a `synchronized` block on a static
/// field or a class literal in an instance method.
pub(crate) struct InstanceStateUnderStaticLock(RuleInfo);

impl InstanceStateUnderStaticLock {
    pub(crate) fn new() -> Self {
        Self(info(
            "class-wide-lock-for-instance-field",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "an instance field is changed under a lock shared by all instances, so unrelated objects wait for each other",
        ))
    }
}

impl Default for InstanceStateUnderStaticLock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InstanceStateUnderStaticLock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for block in cx.nodes_of(SYNCHRONIZED_STMT) {
            let Some(lock) = block.first_child() else { continue };
            let shared = lock.kind() == CLASS_LITERAL
                || scopes
                    .variable_of(lock)
                    .is_some_and(|v| v.kind == VarKind::Field && v.has_modifier(STATIC_KW));
            if !shared {
                continue;
            }
            let instance = crate::syntax::enclosing(block)
                .find(|a| a.kind() == METHOD_DECL)
                .is_some_and(|m| !crate::decl::has_modifier(m, STATIC_KW));
            if !instance {
                continue;
            }
            let writes = block.descendants().filter(|d| d.kind() == ASSIGN_EXPR).find(|a| {
                a.first_child()
                    .and_then(|t| scopes.variable_of(t))
                    .is_some_and(|v| v.kind == VarKind::Field && !v.has_modifier(STATIC_KW))
            });
            if let Some(assign) = writes {
                found.push(assign);
            }
        }
        for assign in found {
            cx.report(assign, "this instance field is guarded by a lock all instances share").emit();
        }
    }
}
