use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// A `<button role="heading">` or an `<a href role="img">` still works as a control, but
/// assistive technology announces it as content, so users do not learn that they can
/// operate it.
///
/// Reported are links with `href`, buttons and form controls with a literal role of plain
/// content, such as heading, img, listitem, article or presentation.
pub(crate) struct ContentRoleOnControl(RuleInfo);

impl ContentRoleOnControl {
    pub(crate) fn new() -> Self {
        Self(info(
            "content-role-on-control",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a link, button or form control is given the role of plain content, which hides that it is a control",
        ))
    }
}

impl Default for ContentRoleOnControl {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ContentRoleOnControl {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if !tag.interactive_element() {
                continue;
            }
            let (Some(attr), Some(role)) = (tag.attribute("role"), tag.role()) else { continue };
            if a11y::CONTENT_ROLES.contains(&role.as_str()) {
                cx.report(
                    attr,
                    format!("`<{}>` is a control, but the role `{role}` announces it as content", tag.name),
                )
                .emit();
            }
        }
    }
}
