use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ASSIGN_EXPR, NAME_REF};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{member, operation, unparen};

/// `Foo.prototype.bar = function () {}` is how methods were defined before classes. A
/// class keeps the constructor and its methods together, makes them non-enumerable and
/// supports `super`.
///
/// Reported are assignments of function expressions to `X.prototype.name` where `X` is a
/// name declared in the file.
pub(crate) struct PrototypeMethodAssignment(RuleInfo);

impl PrototypeMethodAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "prototype-method-assignment",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a method is added by assigning a function to a constructor's `prototype`",
        ))
    }
}

impl Default for PrototypeMethodAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PrototypeMethodAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".prototype.") {
            return;
        }
        let scopes = Scopes::of(cx);
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|o| o.operator == "=") else { continue };
            let Some((prototype, _)) = member(op.left) else { continue };
            let Some((owner, "prototype")) = member(prototype) else { continue };
            let owner = unparen(owner);
            if owner.kind() != NAME_REF || !matches!(scopes.resolve(owner), Target::Variable(_)) {
                continue;
            }
            if super::react::is_plain_function(unparen(op.right)) {
                cx.report(op.left, "this method is added to a prototype by hand, as a class would do").emit();
            }
        }
    }
}
