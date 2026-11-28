use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_BODY, EXTENDS_CLAUSE, FIELD_DECL, INTERFACE_DECL, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::name_of;

/// An interface that holds only constants exists so that classes can implement it to use
/// the names without a qualifier. The constants then become part of the public type of
/// every implementing class and its subclasses. A final class with a private constructor,
/// or static imports, give the short names without that.
pub(crate) struct ConstantInterface(RuleInfo);

impl ConstantInterface {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-interface",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an interface declares only constants",
        ))
    }
}

impl Default for ConstantInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantInterface {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INTERFACE_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for interface in cx.nodes_of(INTERFACE_DECL) {
            let Some(body) = interface.child(CLASS_BODY) else { continue };
            let members: Vec<_> = body.children().collect();
            if interface.child(EXTENDS_CLAUSE).is_none()
                && !members.is_empty()
                && members.iter().all(|m| m.kind() == FIELD_DECL)
            {
                found.push((interface, name_of(interface).unwrap_or("this interface").to_owned()));
            }
        }
        for (interface, name) in found {
            cx.report(
                interface.child(NAME).unwrap_or(interface),
                format!("`{name}` declares only constants"),
            )
            .emit();
        }
    }
}
