use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, DECLARATOR, FIELD_DECL, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_supertype, members, name};

/// A class that implements `Serializable` without a `serialVersionUID` gets a version
/// computed from its fields and methods. Adding a method or recompiling with another
/// compiler can change it, and objects stored or sent before then fail to load with an
/// `InvalidClassException`. A declared version changes only when it is changed on purpose.
///
/// Reported for classes that name `Serializable` in their own `implements` clause.
pub(crate) struct MissingSerialVersion(RuleInfo);

impl MissingSerialVersion {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-serial-version",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a serializable class leaves its stream version to be computed from its shape",
        ))
    }
}

impl Default for MissingSerialVersion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MissingSerialVersion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DECL) {
            if !has_supertype(class, "Serializable") {
                continue;
            }
            let declared = members(class).filter(|m| m.kind() == FIELD_DECL).any(|f| {
                f.children().any(|d| d.kind() == DECLARATOR && name(d) == Some(b"serialVersionUID"))
            });
            if declared {
                continue;
            }
            let Some(name) = class.child(NAME) else { continue };
            let text = cx.text_of(name).to_owned();
            cx.report(name, format!("`{text}` is serializable but declares no `serialVersionUID`"))
                .note("its computed version changes with unrelated edits, and stored objects stop loading")
                .emit();
        }
    }
}
