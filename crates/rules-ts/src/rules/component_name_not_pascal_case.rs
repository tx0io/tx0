use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{JSX_OPENING_ELEMENT, JSX_SELF_CLOSING_ELEMENT};

use super::info;
use crate::jsx::tag_name;

/// JSX treats a tag that starts with a capital letter as a component, and React code names
/// components in `PascalCase`, as `UserCard`. Names with underscores or in all capitals
/// read as constants.
///
/// Reported are JSX tags that start with a capital letter and contain an underscore or no
/// lower-case letter, when longer than two characters.
pub(crate) struct ComponentNameNotPascalCase(RuleInfo);

impl ComponentNameNotPascalCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "component-name-not-pascal-case",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a component used in JSX is named in a case other than PascalCase, such as `My_Button` or `BUTTON`",
        ))
    }
}

impl Default for ComponentNameNotPascalCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComponentNameNotPascalCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('<') {
            return;
        }
        let tags: Vec<_> =
            cx.nodes_of(JSX_OPENING_ELEMENT).chain(cx.nodes_of(JSX_SELF_CLOSING_ELEMENT)).collect();
        for opening in tags {
            let element =
                if opening.kind() == JSX_OPENING_ELEMENT { opening.parent() } else { Some(opening) };
            let Some(name) = element.and_then(tag_name) else { continue };
            let last = name.rsplit('.').next().unwrap_or(&name);
            if !last.starts_with(|c: char| c.is_ascii_uppercase()) || last.len() <= 2 {
                continue;
            }
            let underscore = last.trim_end_matches('_').contains('_');
            let capitals = !last.chars().any(|c| c.is_ascii_lowercase());
            if underscore || capitals {
                cx.report(opening, format!("the component `{last}` is not named in PascalCase")).emit();
            }
        }
    }
}
