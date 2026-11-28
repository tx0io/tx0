use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_java::kind::{NAME, THIS_EXPR};
use tx0_rule::replace;

/// `Outer.this` picks the instance of an enclosing class from inside an inner class. Used
/// in `Outer` itself, outside any inner class, it means `this` and only adds a name.
///
/// The fix writes `this`.
pub(crate) struct NeedlessQualifiedThis(RuleInfo);

impl NeedlessQualifiedThis {
    pub(crate) fn new() -> Self {
        Self(info(
            "needless-qualified-this",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`this` is qualified with the name of the class it already refers to",
        ))
    }
}

impl Default for NeedlessQualifiedThis {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NeedlessQualifiedThis {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for this in cx.nodes_of(THIS_EXPR) {
            let Some(qualifier) = this.first_child() else { continue };
            let Some(class) = crate::scope::this_class(this) else { continue };
            let Some(name) = class.child(NAME) else { continue };
            if qualifier.text() == name.text() && qualifier.kind() == tx0_java::kind::NAME_REF {
                found.push(this);
            }
        }
        for this in found {
            cx.report(this, "`this` already refers to this class")
                .fix(Applicability::Safe, "write this", vec![replace(this, "this")])
                .emit();
        }
    }
}
