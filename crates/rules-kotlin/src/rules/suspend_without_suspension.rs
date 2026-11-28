use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `suspend` lets a function call other suspending functions. A function that calls nothing
/// at all never suspends, and the modifier only forces its callers into a coroutine.
/// Overrides, open and abstract members, members of interfaces, and `expect` or `actual`
/// declarations are left out, as their signature is given elsewhere. Reading
/// `coroutineContext` counts as suspending.
pub(crate) struct SuspendWithoutSuspension(RuleInfo);

impl SuspendWithoutSuspension {
    pub(crate) fn new() -> Self {
        Self(info(
            "suspend-without-calls",
            Tier::Recommended,
            Level::Warning,
            &["smell", "concurrency"],
            "a `suspend` function calls nothing, so it can never suspend",
        ))
    }
}

impl Default for SuspendWithoutSuspension {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SuspendWithoutSuspension {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if !has_modifier(decl, SUSPEND_KW)
                || [OVERRIDE_KW, OPEN_KW, ABSTRACT_KW, ACTUAL_KW, EXPECT_KW]
                    .iter()
                    .any(|k| has_modifier(decl, *k))
            {
                continue;
            }
            let in_interface = enclosing_class(decl).is_some_and(|c| c.child_token(INTERFACE_KW).is_some());
            let Some(body) = function_body(decl) else { continue };
            if in_interface {
                continue;
            }
            let may_suspend = std::iter::once(body).chain(body.descendants()).any(|n| {
                matches!(
                    n.kind(),
                    CALL_EXPR
                        | FOR_STMT
                        | LAMBDA_EXPR
                        | ANON_FUN
                        | CALLABLE_REF
                        | INDEX_EXPR
                        | PROPERTY_DELEGATE
                ) || n.kind() == NAME_REF && text(n) == "coroutineContext"
                    || n.kind() == BINARY_EXPR && operator(n).is_some_and(|op| op.kind() == IDENT)
                    || n.kind() == ASSIGNMENT && operator(n).is_some_and(|op| op.kind() != EQ)
            });
            if may_suspend {
                continue;
            }
            let Some(name) = decl.child(NAME) else { continue };
            cx.report(name, format!("`{}` is `suspend` but calls nothing that could suspend", text(name)))
                .note("remove `suspend`")
                .emit();
        }
    }
}
