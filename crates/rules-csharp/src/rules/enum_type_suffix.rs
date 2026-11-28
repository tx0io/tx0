use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ENUM_DECL, NAME};
use tx0_rule::{Context, Rule};

use crate::syntax::name_text;

use super::info;

/// The naming guidelines leave the kind of a type out of its name: callers see that `Color`
/// is an enum. `ColorEnum` or `OptionFlags` repeat it.
pub(crate) struct EnumTypeSuffix(RuleInfo);

impl EnumTypeSuffix {
    pub(crate) fn new() -> Self {
        Self(info(
            "enum-type-suffix",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an enum's name ends in `Enum` or `Flags`",
        ))
    }
}

impl Default for EnumTypeSuffix {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnumTypeSuffix {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(ENUM_DECL) {
            let name = name_text(decl);
            if (name.ends_with("Enum") && name.len() > 4) || (name.ends_with("Flags") && name.len() > 5) {
                cx.report(
                    decl.child(NAME).unwrap_or(decl),
                    format!("the enum `{name}` has its kind in its name"),
                )
                .emit();
            }
        }
    }
}
