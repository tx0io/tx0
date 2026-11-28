use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ABSTRACT_KW, CLASS_DECL, CONSTRUCTOR_DECL, NAME, PUBLIC_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_modifier, has_supertype, members, parameters};

/// Reading an `Externalizable` object starts by calling its public constructor without
/// parameters, then `readExternal`. A class that declares constructors, none of them public
/// and without parameters, cannot be read back: deserialization fails with an
/// `InvalidClassException`.
pub(crate) struct ExternalizableWithoutNoArg(RuleInfo);

impl ExternalizableWithoutNoArg {
    pub(crate) fn new() -> Self {
        Self(info(
            "externalizable-without-no-arg",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `Externalizable` class has no public constructor without parameters, so it cannot be read back",
        ))
    }
}

impl Default for ExternalizableWithoutNoArg {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExternalizableWithoutNoArg {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DECL) {
            if !has_supertype(class, "Externalizable") || has_modifier(class, ABSTRACT_KW) {
                continue;
            }
            let constructors: Vec<_> = members(class).filter(|m| m.kind() == CONSTRUCTOR_DECL).collect();
            if constructors.is_empty() {
                continue;
            }
            let usable =
                constructors.iter().any(|c| parameters(*c).is_empty() && has_modifier(*c, PUBLIC_KW));
            if usable {
                continue;
            }
            let Some(name) = class.child(NAME) else { continue };
            let text = cx.text_of(name).to_owned();
            cx.report(name, format!("`{text}` has no public constructor without parameters"))
                .note("reading an `Externalizable` object calls that constructor first")
                .emit();
        }
    }
}
