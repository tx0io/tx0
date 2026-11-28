use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{NAME, TYPE_PARAM};
use tx0_rule::{Context, Rule};

use crate::syntax::name_text;

use super::info;

/// The convention `T`, `TKey`, `TResult` marks a name as a type parameter wherever it
/// appears, so that `TKey` is not mistaken for a concrete type named `Key`.
pub(crate) struct TypeParameterWithoutTPrefix(RuleInfo);

impl TypeParameterWithoutTPrefix {
    pub(crate) fn new() -> Self {
        Self(info(
            "type-parameter-without-t-prefix",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a type parameter is named neither `T` nor `T` followed by a capitalized word",
        ))
    }
}

impl Default for TypeParameterWithoutTPrefix {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeParameterWithoutTPrefix {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for param in cx.nodes_of(TYPE_PARAM) {
            let name = name_text(param);
            let mut chars = name.chars();
            let ok = match (chars.next(), chars.next()) {
                (Some('T'), None) => true,
                (Some('T'), Some(c)) => c.is_ascii_uppercase() || c.is_ascii_digit(),
                _ => false,
            };
            if !ok {
                cx.report(
                    param.child(NAME).unwrap_or(param),
                    format!("the type parameter `{name}` is not named `T...`"),
                )
                .emit();
            }
        }
    }
}
