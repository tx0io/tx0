use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{AS_EXPR, PAREN_EXPR, TYPE_ASSERTION};

use super::info;
use crate::syntax::{recovered, simple_type_name, unparen};

/// `value as unknown as Config`, `<Config>(<any>value)`: asserting first to `unknown` or
/// `any` and then to the wanted type forces any value into any type, which the compiler
/// would otherwise reject as an assertion between unrelated types. The second type is
/// then trusted without any check.
///
/// Test doubles and code at the edges of untyped libraries do this on purpose, which is
/// why the rule is strict.
pub(crate) struct CastThroughUnknown(RuleInfo);

impl CastThroughUnknown {
    pub(crate) fn new() -> Self {
        Self(info(
            "cast-through-unknown",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a value is cast to `unknown` or `any` and then to another type, bypassing the check",
        ))
    }
}

impl Default for CastThroughUnknown {
    fn default() -> Self {
        Self::new()
    }
}

/// The asserted expression and the type of an `as` expression or angle-bracket assertion.
fn parts(node: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, SyntaxNode<'_>)> {
    match node.kind() {
        k if k == AS_EXPR => Some((node.first_child()?, node.children().nth(1)?)),
        k if k == TYPE_ASSERTION => Some((node.children().nth(1)?, node.first_child()?)),
        _ => None,
    }
}

impl Rule for CastThroughUnknown {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [AS_EXPR, TYPE_ASSERTION] {
            for outer in cx.nodes_of(kind) {
                let Some((operand, _)) = parts(outer) else { continue };
                let Some((_, inner_type)) = parts(unparen(operand)) else { continue };
                let Some(name @ ("unknown" | "any")) = simple_type_name(inner_type) else { continue };
                if outer.parent().is_some_and(|p| p.kind() == PAREN_EXPR && parts(p).is_some())
                    || recovered(outer)
                {
                    continue;
                }
                cx.report(
                    outer,
                    format!("asserting through `{name}` forces the value into a type without a check"),
                )
                .emit();
            }
        }
    }
}
