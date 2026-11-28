use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{TYPE_ALIAS_DECL, TYPE_PARAMS, TYPE_REF};

use super::info;

/// `type UserId = string` gives a second name to `string` that TypeScript treats as fully
/// interchangeable with it, so the name suggests a distinction the compiler does not
/// make. Using the type directly, or a branded type, is clearer.
///
/// Reported are type aliases without type parameters whose type is a primitive keyword or
/// a single type name without type arguments.
pub(crate) struct AliasOfSingleType(RuleInfo);

impl AliasOfSingleType {
    pub(crate) fn new() -> Self {
        Self(info(
            "alias-of-single-type",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a type alias only renames another named type or a primitive",
        ))
    }
}

impl Default for AliasOfSingleType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AliasOfSingleType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for alias in cx.nodes_of(TYPE_ALIAS_DECL) {
            if alias.child(TYPE_PARAMS).is_some() {
                continue;
            }
            let Some(target) = alias.children().last() else { continue };
            let renamed = target.kind() == TYPE_REF && crate::syntax::simple_type_name(target).is_some();
            if renamed {
                let name = alias.child(tx0_ts::kind::NAME).unwrap_or(alias);
                cx.report(
                    name,
                    format!("this alias only renames `{}`", String::from_utf8_lossy(target.text())),
                )
                .emit();
            }
        }
    }
}
