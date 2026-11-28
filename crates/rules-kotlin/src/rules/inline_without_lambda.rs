use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Inlining pays off when it removes the allocation of lambdas passed to the function, or when
/// it lets a type parameter be `reified`. Without either, `inline` copies the body into every
/// caller and grows the code for no gain; the compiler warns about it.
pub(crate) struct InlineWithoutLambda(RuleInfo);

impl InlineWithoutLambda {
    pub(crate) fn new() -> Self {
        Self(info(
            "inline-without-function-parameter",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an `inline` function takes no function and has no `reified` type parameter",
        ))
    }
}

impl Default for InlineWithoutLambda {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InlineWithoutLambda {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if !has_modifier(decl, INLINE_KW) || function_body(decl).is_none() {
                continue;
            }
            let reified = decl.child(TYPE_PARAMS).is_some_and(|ps| {
                ps.descendants()
                    .any(|n| n.kind() == MODIFIERS && n.child_tokens().any(|t| t.kind() == REIFIED_KW))
            });
            let takes_function = params(decl).iter().any(|p| {
                declared_type(*p).is_some_and(|t| {
                    t.kind() == FUNCTION_TYPE
                        || t.descendants().any(|d| d.kind() == FUNCTION_TYPE) && t.kind() != USER_TYPE
                })
            });
            let receiver_function =
                decl.child(RECEIVER_TYPE).is_some_and(|r| r.descendants().any(|d| d.kind() == FUNCTION_TYPE));
            if reified
                || takes_function
                || receiver_function
                || !annotations(decl).is_empty()
                || is_local(decl)
            {
                continue;
            }
            let Some(at) = decl.child(NAME) else { continue };
            cx.report(
                at,
                format!("`{}` is `inline` without a function parameter or a `reified` type", text(at)),
            )
            .emit();
        }
    }
}
