use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, METHOD_DECL};

use crate::decl;

/// `Cloneable` only permits `Object.clone()`, which stays `protected`; without a public
/// `clone()` override, code outside the class cannot copy the object, and the shallow copy
/// `Object.clone` makes may share mutable fields, as the `Cloneable` documentation
/// explains.
///
/// Reported is a class that implements `Cloneable`, extends no other class from which it
/// could inherit a `clone()`, and declares none.
pub(crate) struct CloneableWithoutClone(RuleInfo);

impl CloneableWithoutClone {
    pub(crate) fn new() -> Self {
        Self(info(
            "cloneable-without-override",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a class implements Cloneable but does not override clone()",
        ))
    }
}

impl Default for CloneableWithoutClone {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CloneableWithoutClone {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !decl::has_supertype(class, "Cloneable")
                || class.child(tx0_java::kind::EXTENDS_CLAUSE).is_some()
            {
                continue;
            }
            if !decl::members(class).any(|m| m.kind() == METHOD_DECL && decl::is_method(m, "clone", 0)) {
                found.push((
                    class.child(tx0_java::kind::NAME).unwrap_or(class),
                    "this class is `Cloneable` but does not override `clone()`",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
