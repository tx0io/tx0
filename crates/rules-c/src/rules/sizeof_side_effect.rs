use tx0_c::kind::{ASSIGN_EXPR, MINUS2, PLUS2, POSTFIX_EXPR, PREFIX_EXPR, SIZEOF_EXPR, TYPE_NAME};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::Scopes;

/// `n = sizeof(buf[i++]);`: the operand of `sizeof` is not evaluated, unless it is a
/// variable-length array, so the increment or assignment in it never happens.
///
/// Only operands that are expressions count, not type names, and only changes written
/// with `++`, `--` or an assignment operator; a call inside `sizeof` is a common way to
/// name the type of its result.
pub(crate) struct SizeofSideEffect(RuleInfo);

impl SizeofSideEffect {
    pub(crate) fn new() -> Self {
        Self(info(
            "sizeof-side-effect",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the operand of `sizeof` changes a variable, which never happens since it is not evaluated",
        ))
    }
}

impl Default for SizeofSideEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SizeofSideEffect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SIZEOF_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(SIZEOF_EXPR) {
            let Some(operand) = expr.first_child() else { continue };
            if operand.kind() == TYPE_NAME {
                continue;
            }
            let Some(change) = std::iter::once(operand).chain(operand.descendants()).find(|n| changes(*n))
            else {
                continue;
            };
            if !as_written(&scopes, expr) {
                continue;
            }
            cx.report(
                change,
                "this change inside `sizeof` never happens, since `sizeof` does not evaluate its operand",
            )
            .emit();
        }
    }
}

fn changes(node: SyntaxNode<'_>) -> bool {
    let kind = node.kind();
    kind == ASSIGN_EXPR
        || ((kind == PREFIX_EXPR || kind == POSTFIX_EXPR)
            && node.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2))
}
