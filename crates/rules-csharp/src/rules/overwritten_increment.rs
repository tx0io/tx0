use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ASSIGN_EXPR, IDENT, LOCAL_DECL, MINUS2, MODIFIERS, NAME_REF, OUT_KW, PARAM, PLUS2, POSTFIX_EXPR, REF_KW,
    RETURN_STMT, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{one_line, operation, plain_path, same_tokens, unparen};
use crate::types::declaration;

/// `i = i++` reads `i`, increments it and then assigns the old value back, so `i` does not
/// change. `i++` alone, or `i += 1`, was meant. The same holds for `return x++` on a local,
/// whose increment is lost when the method returns.
pub(crate) struct OverwrittenIncrement(RuleInfo);

impl OverwrittenIncrement {
    pub(crate) fn new() -> Self {
        Self(info(
            "overwritten-increment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a variable is assigned its own postfix increment or decrement, as in `i = i++`",
        ))
    }
}

impl Default for OverwrittenIncrement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverwrittenIncrement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            let right = unparen(op.right);
            if op.operator != "=" || right.kind() != POSTFIX_EXPR {
                continue;
            }
            let Some(token) = right.child_tokens().next() else { continue };
            if token.kind() != PLUS2 && token.kind() != MINUS2 {
                continue;
            }
            let Some(operand) = right.first_child() else { continue };
            if same_tokens(op.left, operand) && plain_path(operand) {
                let shown = one_line(cx, assign);
                cx.report(
                    assign,
                    format!("`{shown}` assigns the old value back, so the variable does not change"),
                )
                .emit();
            }
        }
        for ret in cx.nodes_of(RETURN_STMT) {
            let Some(value) = ret.first_child().map(unparen) else { continue };
            if value.kind() != POSTFIX_EXPR
                || value.child_tokens().next().is_none_or(|t| t.kind() != PLUS2 && t.kind() != MINUS2)
            {
                continue;
            }
            let Some(operand) = value.first_child() else { continue };
            if operand.kind() != NAME_REF || !is_local(operand) {
                continue;
            }
            let shown = one_line(cx, value);
            cx.report(value, format!("the increment in `return {shown}` is lost")).emit();
        }
    }
}

/// Whether a name refers to a local variable or parameter of the enclosing member.
fn is_local(name: SyntaxNode<'_>) -> bool {
    let Some(text) = name.child_token(IDENT).map(|t| t.text().to_vec()) else { return false };
    let Some(decl) = declaration(name, &text) else { return false };
    decl.parent().is_some_and(|p| {
        p.kind() == PARAM
            && !p
                .child(MODIFIERS)
                .is_some_and(|m| m.child_tokens().any(|t| t.kind() == REF_KW || t.kind() == OUT_KW))
            || p.kind() == VAR_DECLARATOR && p.parent().is_some_and(|d| d.kind() == LOCAL_DECL)
    })
}
