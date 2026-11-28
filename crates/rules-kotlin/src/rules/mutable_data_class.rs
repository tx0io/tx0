use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A data class compares and hashes by its properties. With a `var`, an instance put into a set
/// or used as a map key can change its hash afterwards and get lost there. `copy` makes changed
/// instances without that risk.
pub(crate) struct MutableDataClass(RuleInfo);

impl MutableDataClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutable-data-class-property",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a data class has a `var` property, so its equality and hash code change over time",
        ))
    }
}

impl Default for MutableDataClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MutableDataClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(CLASS_DECL) {
            if !has_modifier(decl, DATA_KW) {
                continue;
            }
            for param in params(decl) {
                if param.child_token(VAR_KW).is_none() {
                    continue;
                }
                let Some(at) = param.child(NAME) else { continue };
                cx.report(at, format!("`{}` is a `var` in a data class", text(at)))
                    .note("use `val` and `copy`")
                    .emit();
            }
        }
    }
}
