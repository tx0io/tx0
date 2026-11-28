use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{DECLARATOR, NAME, TYPE_ANNOTATION};

use super::info;
use crate::syntax::{member, unparen};

/// `const name = user.name;` names the property twice; `const { name } = user;` names it
/// once and groups several such reads.
///
/// Reported are `const` and `let` declarations of a single name initialized with a property
/// of the same name.
pub(crate) struct PropertyCopiedToSameName(RuleInfo);

impl PropertyCopiedToSameName {
    pub(crate) fn new() -> Self {
        Self(info(
            "property-copied-to-same-name",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a variable is declared with the value of a property of the same name, which destructuring writes once",
        ))
    }
}

impl Default for PropertyCopiedToSameName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PropertyCopiedToSameName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for declarator in cx.nodes_of(DECLARATOR) {
            let Some(name) = declarator.first_child().filter(|n| n.kind() == NAME) else { continue };
            if declarator.child(TYPE_ANNOTATION).is_some()
                || declarator.parent().is_some_and(|d| d.child_token(tx0_ts::kind::VAR_KW).is_some())
            {
                continue;
            }
            let Some(value) = declarator.children().last().map(unparen).filter(|v| *v != name) else {
                continue;
            };
            if value.kind() != tx0_ts::kind::MEMBER_EXPR
                || value.child_token(tx0_ts::kind::QUESTION_DOT).is_some()
            {
                continue;
            }
            if member(value).is_some_and(|(_, property)| property.as_bytes() == name.text()) {
                cx.report(
                    declarator,
                    "this copies a property to a variable of the same name, which destructuring says once",
                )
                .emit();
            }
        }
    }
}
