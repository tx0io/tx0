use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CONSTRUCTOR_DECL, FIELD_ACCESS, FINAL_KW, INITIALIZER, SYNCHRONIZED_STMT, THIS_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::changed_by;
use super::info;
use crate::scope::{Scopes, VarKind};
use crate::syntax::recovered;

/// `synchronized (lock)` protects nothing once another method runs `lock = new Object()`:
/// threads that read the field before and after the assignment take different monitors and
/// run the guarded code at the same time. A lock must stay the same object for as long as
/// it guards anything, which the Java memory model's rules on monitors make necessary.
///
/// Reported is a `synchronized` block on a field of this file that is assigned outside its
/// declaration, constructors, initializers and the methods that set up copies and
/// deserialized objects: `readObject`, `readResolve`, `readObjectNoData` and `clone`.
pub(crate) struct ReassignedLockField(RuleInfo);

impl ReassignedLockField {
    pub(crate) fn new() -> Self {
        Self(info(
            "reassigned-lock-field",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a synchronized block locks a field that other code assigns, so threads can hold different locks",
        ))
    }
}

impl Default for ReassignedLockField {
    fn default() -> Self {
        Self::new()
    }
}

/// Methods that set up a new object as constructors do.
const SETUP: [&[u8]; 4] = [b"readObject", b"readResolve", b"clone", b"readObjectNoData"];

impl Rule for ReassignedLockField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SYNCHRONIZED_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for stmt in cx.nodes_of(SYNCHRONIZED_STMT) {
            let Some(lock) = stmt.first_child() else { continue };
            let Some(var) = scopes.variable_of(lock) else { continue };
            if var.kind != VarKind::Field || var.has_modifier(FINAL_KW) || recovered(stmt) {
                continue;
            }
            let assignment = scopes.references(var).find_map(|reference| {
                let mut target = reference.parent();
                if let Some(parent) = target.parent()
                    && parent.kind() == FIELD_ACCESS
                {
                    let on_this = parent
                        .first_child()
                        .is_some_and(|r| r.kind() == THIS_EXPR && r.first_child().is_none());
                    if !on_this {
                        return None;
                    }
                    target = parent;
                }
                let assigner = target.parent()?;
                if changed_by(assigner) != Some(target) {
                    return None;
                }
                let owner = assigner.ancestors().find(|a| {
                    super::support::CODE_OWNERS.contains(&a.kind()) || a.kind() == tx0_java::kind::LAMBDA_EXPR
                });
                let setup = owner.is_some_and(|a| {
                    a.kind() == CONSTRUCTOR_DECL
                        || a.kind() == INITIALIZER
                        || crate::decl::name(a).is_some_and(|n| SETUP.contains(&n))
                });
                (!setup).then_some(assigner)
            });
            if let Some(assignment) = assignment {
                found.push((lock, assignment, String::from_utf8_lossy(var.name.text()).into_owned()));
            }
        }
        for (lock, assignment, name) in found {
            cx.report(lock, format!("`{name}` is assigned elsewhere, so threads may lock different objects"))
                .label(assignment, "assigned here")
                .emit();
        }
    }
}
