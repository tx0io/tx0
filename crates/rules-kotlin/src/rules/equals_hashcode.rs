use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Equal objects must have equal hash codes, or hash-based collections lose them: a `HashSet`
/// holds two equal elements, and a `HashMap` does not find a key that is in it. A class that
/// overrides `equals` keeps the identity hash code of `Any`, which differs between equal
/// instances. Objects are left alone, as there is only one instance of each.
pub(crate) struct EqualsHashcode(RuleInfo);

impl EqualsHashcode {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-without-hashcode",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a class overrides `equals` without `hashCode`",
        ))
    }
}

impl Default for EqualsHashcode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsHashcode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CLASS_BODY) {
            if node.parent().is_none_or(|p| p.kind() != CLASS_DECL) {
                continue;
            }
            let members: Vec<_> =
                node.children().filter(|c| c.kind() == FUN_DECL && has_modifier(*c, OVERRIDE_KW)).collect();
            let equals = members.iter().find(|f| name_of(**f) == Some("equals") && params(**f).len() == 1);
            let hash = members.iter().find(|f| name_of(**f) == Some("hashCode") && params(**f).is_empty());
            let (Some(present), None) = (equals, hash) else { continue };
            let Some(at) = present.child(NAME) else { continue };
            cx.report(at, "`equals` is overridden without `hashCode`")
                .note("equal objects must have equal hash codes; override both")
                .emit();
        }
    }
}
