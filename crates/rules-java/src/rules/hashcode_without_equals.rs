use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ABSTRACT_KW, CLASS_DECL, EXTENDS_CLAUSE, METHOD_DECL, NAME, STATIC_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_modifier, is_method, members, name_text};

/// A class that overrides `hashCode()` but not `equals(Object)` keeps the identity
/// comparison of `Object`: the hash code then says nothing that `equals` agrees with, and a
/// second object with the same value is not found in a `HashSet`. The two methods are
/// written together or not at all.
///
/// Only classes that extend nothing are reported, and abstract classes are left alone.
pub(crate) struct HashcodeWithoutEquals(RuleInfo);

impl HashcodeWithoutEquals {
    pub(crate) fn new() -> Self {
        Self(info(
            "hashcode-without-equals",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a class overrides `hashCode` but not `equals`",
        ))
    }
}

impl Default for HashcodeWithoutEquals {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HashcodeWithoutEquals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DECL) {
            if has_modifier(class, ABSTRACT_KW) || class.child(EXTENDS_CLAUSE).is_some() {
                continue;
            }
            let methods: Vec<_> =
                members(class).filter(|m| m.kind() == METHOD_DECL && !has_modifier(*m, STATIC_KW)).collect();
            let Some(hash) = methods.iter().find(|m| is_method(**m, "hashCode", 0)) else { continue };
            if methods.iter().any(|m| is_method(*m, "equals", 1)) {
                continue;
            }
            let Some(name) = hash.child(NAME) else { continue };
            let class_name = name_text(class);
            cx.report(name, format!("`{class_name}` overrides `hashCode` but not `equals`"))
                .note("`equals` still compares identity, which the hash code does not reflect")
                .emit();
        }
    }
}
