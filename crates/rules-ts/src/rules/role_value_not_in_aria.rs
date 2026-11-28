use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Browsers ignore a role they do not know, so the element keeps its own semantics and the
/// intended one is lost; a misspelled role is the usual cause. Abstract roles such as
/// `widget` or `landmark` only structure the specification and must not appear in content.
///
/// Reported are literal `role` values that are empty, abstract or not defined by WAI-ARIA
/// 1.2, its digital publishing module (`doc-`) or its graphics module (`graphics-`).
pub(crate) struct RoleValueNotInAria(RuleInfo);

impl RoleValueNotInAria {
    pub(crate) fn new() -> Self {
        Self(info(
            "role-value-not-in-aria",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `role` attribute names a role that WAI-ARIA does not define, or an abstract one",
        ))
    }
}

impl Default for RoleValueNotInAria {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RoleValueNotInAria {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            let Some(attr) = tag.attribute("role").filter(|_| tag.text("role").is_some()) else { continue };
            let roles = tag.roles();
            if roles.is_empty() {
                cx.report(attr, "this `role` is empty").emit();
                continue;
            }
            for role in roles {
                if a11y::ABSTRACT_ROLES.contains(&role.as_str()) {
                    cx.report(attr, format!("`{role}` is an abstract role, which content must not use"))
                        .emit();
                } else if !a11y::known_role(&role) {
                    cx.report(attr, format!("`{role}` is not a role that WAI-ARIA defines")).emit();
                }
            }
        }
    }
}
