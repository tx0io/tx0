use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// An `equals` that always returns `true` makes all objects equal, including `null` and
/// objects of other types; one that always returns `false` makes an object unequal to
/// itself. Both break collections that rely on equality.
pub(crate) struct ConstantEquals(RuleInfo);

impl ConstantEquals {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-ignores-argument",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`equals` returns `true` or `false` for every argument",
        ))
    }
}

impl Default for ConstantEquals {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantEquals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if name_of(decl) != Some("equals") || !has_modifier(decl, OVERRIDE_KW) || params(decl).len() != 1
            {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            let value = if body.kind() == BLOCK {
                match statements(body).as_slice() {
                    [only] if only.kind() == RETURN_EXPR => only.first_child(),
                    _ => None,
                }
            } else {
                Some(body)
            };
            let Some(value) = value else { continue };
            if !is_literal(value, &[TRUE_KW, FALSE_KW]) {
                continue;
            }
            cx.report(value, format!("`equals` returns `{}` whatever it is given", text(value))).emit();
        }
    }
}
