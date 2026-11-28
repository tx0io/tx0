use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{INTERFACE_DECL, NAME};
use tx0_rule::{Context, Rule};

use crate::syntax::name_text;

use super::info;

/// .NET names interfaces `IComparable`, `IDisposable`, `IRepository`: the prefix tells a
/// reader at a glance that a type in a base list is an interface and not the base class.
pub(crate) struct InterfaceWithoutIPrefix(RuleInfo);

impl InterfaceWithoutIPrefix {
    pub(crate) fn new() -> Self {
        Self(info(
            "interface-without-i-prefix",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an interface's name does not start with `I` followed by a capital letter",
        ))
    }
}

impl Default for InterfaceWithoutIPrefix {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InterfaceWithoutIPrefix {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(INTERFACE_DECL) {
            let name = name_text(decl);
            let mut chars = name.chars();
            let ok = chars.next() == Some('I')
                && chars.next().is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
            if !ok {
                cx.report(
                    decl.child(NAME).unwrap_or(decl),
                    format!("the interface `{name}` is not named `I...`"),
                )
                .emit();
            }
        }
    }
}
