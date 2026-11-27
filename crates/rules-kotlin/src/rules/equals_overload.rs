use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `fun equals(other: Point): Boolean` declares a new function next to `equals(other: Any?)`.
/// `==`, collections and every generic code call the inherited one, which ignores it.
pub(crate) struct EqualsOverload(RuleInfo);

impl EqualsOverload {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-with-narrow-parameter",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`equals` is declared with a parameter other than `Any?`, which overloads instead of overriding",
        ))
    }
}

impl Default for EqualsOverload {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsOverload {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if name_of(decl) != Some("equals")
                || has_modifier(decl, OVERRIDE_KW)
                || decl.child(RECEIVER_TYPE).is_some()
            {
                continue;
            }
            let all = params(decl);
            let [param] = all.as_slice() else { continue };
            let Some(ty) = declared_type(*param) else { continue };
            if type_name(ty) == Some("Any") {
                continue;
            }
            if return_type(decl).and_then(type_name) != Some("Boolean") {
                continue;
            }
            let Some(at) = decl.child(NAME) else { continue };
            cx.report(
                at,
                format!("`equals({})` overloads `equals(Any?)` instead of overriding it", one_line(ty)),
            )
            .note("`==` and collections call `equals(Any?)`; override that one")
            .emit();
        }
    }
}
