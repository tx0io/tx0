use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// HTML elements carry a role of their own: a `<button>` is a button and a `<nav>` is
/// navigation. Setting the same role again adds nothing and suggests the element lacked it.
///
/// Reported are literal `role` values equal to the role the element has by itself, for
/// elements whose role does not depend on their context or name. Lists are left alone,
/// since `role="list"` brings back the list semantics that some browsers drop together with
/// the bullets.
pub(crate) struct RoleRepeatsImplicit(RuleInfo);

impl RoleRepeatsImplicit {
    pub(crate) fn new() -> Self {
        Self(info(
            "role-repeats-implicit",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an element is given the role that it has already",
        ))
    }
}

impl Default for RoleRepeatsImplicit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RoleRepeatsImplicit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            let (Some(attr), Some(role)) = (tag.attribute("role"), tag.role()) else { continue };
            if a11y::implicit_role(&tag) == Some(role.as_str()) {
                cx.report(attr, format!("`<{}>` has the role `{role}` already", tag.name)).emit();
            }
        }
    }
}
