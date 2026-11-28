use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ENUM_BODY, ENUM_DECL, ENUM_MEMBER, NAME};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_attribute, int_value, name_text};

use super::info;

/// The default value of every enum is 0. For a set of flags, 0 means "no flag set"; without
/// a member for it, typically named `None`, a fresh variable holds a value with no name and
/// tests against it read poorly.
pub(crate) struct FlagsEnumWithoutZero(RuleInfo);

impl FlagsEnumWithoutZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "flags-enum-without-zero",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `[Flags]` enum has no member with the value 0",
        ))
    }
}

impl Default for FlagsEnumWithoutZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FlagsEnumWithoutZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(ENUM_DECL) {
            if !has_attribute(decl, "Flags") {
                continue;
            }
            let values: Vec<_> = decl
                .child(ENUM_BODY)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|m| m.kind() == ENUM_MEMBER)
                .collect();
            if values.is_empty() {
                continue;
            }
            let all_known = values.iter().all(|m| {
                m.children()
                    .filter(|c| c.kind() != NAME && c.kind() != tx0_csharp::kind::MODIFIERS)
                    .last()
                    .is_some_and(|v| int_value(v).is_some())
            });
            let zero = values.iter().any(|m| {
                m.children()
                    .filter(|c| c.kind() != NAME && c.kind() != tx0_csharp::kind::MODIFIERS)
                    .last()
                    .is_some_and(|v| int_value(v) == Some(0))
            });
            if all_known && !zero {
                let name = name_text(decl);
                cx.report(
                    decl.child(NAME).unwrap_or(decl),
                    format!("the flags enum `{name}` has no member for 0"),
                )
                .emit();
            }
        }
    }
}
