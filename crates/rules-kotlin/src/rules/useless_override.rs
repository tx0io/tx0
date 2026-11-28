use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `override fun start() = super.start()` does what the inherited function does anyway.
/// Overrides with annotations or with other modifiers than `override` and visibility are left
/// out, as they may change how the member is seen.
pub(crate) struct UselessOverride(RuleInfo);

impl UselessOverride {
    pub(crate) fn new() -> Self {
        Self(info(
            "override-only-calls-super",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an override only calls the overridden function with the same arguments",
        ))
    }
}

impl Default for UselessOverride {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UselessOverride {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if !has_modifier(decl, OVERRIDE_KW) || !annotations(decl).is_empty() {
                continue;
            }
            let other_modifiers = decl.child(MODIFIERS).is_some_and(|m| {
                m.child_tokens()
                    .any(|t| !matches!(t.kind(), OVERRIDE_KW | PUBLIC_KW | PROTECTED_KW | INTERNAL_KW))
            });
            let Some(name) = name_of(decl) else { continue };
            let Some(body) = function_body(decl) else { continue };
            if other_modifiers {
                continue;
            }
            let only = if body.kind() == BLOCK {
                match statements(body).as_slice() {
                    [one] if one.kind() == RETURN_EXPR => one.first_child(),
                    [one] => Some(*one),
                    _ => None,
                }
            } else {
                Some(body)
            };
            let Some(call) = only.map(unparen).and_then(Call::of) else { continue };
            let calls_super =
                call.receiver().is_some_and(|r| r.kind() == SUPER_EXPR && r.child_token(LT).is_none());
            if !calls_super || call.name() != Some(name) || !call.lambdas().is_empty() {
                continue;
            }
            let names: Vec<_> = params(decl).iter().filter_map(|p| name_of(*p)).collect();
            let args = call.args();
            let same = args.len() == names.len()
                && args.iter().zip(&names).all(|(a, n)| a.kind() == NAME_REF && text(*a) == *n)
                && call.node.child(ARG_LIST).is_some_and(|l| !text(l).contains('='));
            if !same {
                continue;
            }
            let at = decl.child(NAME).unwrap_or(decl);
            cx.report(at, format!("`{name}` only calls the function it overrides"))
                .note("remove the override")
                .emit();
        }
    }
}
