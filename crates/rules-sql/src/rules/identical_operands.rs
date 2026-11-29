use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    AND_KW, BINARY_EXPR, CALL_EXPR, EQ, EQ2, GT, GT_EQ, LT, LT_EQ, MINUS, NEQ, OR_KW, SLASH,
};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{binary, call_name, has_error, is_constant, same_code};

/// `a.x = a.x`, `x - x`, `p AND p`: the same expression on both sides of an operator whose
/// result is then fixed, or which repeats a condition. It is usually a copy that was meant
/// to name another column, table alias or variable.
///
/// Constants are left to other rules, and so are expressions that call functions whose
/// result changes from call to call, such as `random()` or `NEWID()`.
pub(crate) struct IdenticalOperands(RuleInfo);

impl IdenticalOperands {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-operands",
            Tier::Default,
            Level::Error,
            &["bug"],
            "both operands of a comparison, logical or arithmetic operator are the same expression",
        ))
    }
}

impl Default for IdenticalOperands {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalOperands {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            let op = b.op.kind();
            if ![EQ, EQ2, NEQ, LT, GT, LT_EQ, GT_EQ, AND_KW, OR_KW, MINUS, SLASH].contains(&op) {
                continue;
            }
            // The cheap tests first: `has_error` reads the whole subtree, which on a long chain
            // of operators is the rest of the chain at every level.
            if is_constant(b.left) || !same_code(b.left, b.right) || has_error(node) || volatile(b.left) {
                continue;
            }
            let op_text = String::from_utf8_lossy(b.op.text()).into_owned();
            super::report(cx, node, format!("both sides of `{op_text}` are the same expression"))
                .label(b.right, "same as the left side")
                .emit();
        }
    }
}

/// Whether an expression calls a function whose result differs between calls.
fn volatile(node: SyntaxNode<'_>) -> bool {
    const VOLATILE: &[&str] = &[
        "random",
        "uuid_generate_v1",
        "uuid_generate_v1mc",
        "now",
        "getdate",
        "sysdatetime",
        "rand",
        "newid",
        "newsequentialid",
        "sys_guid",
        "uuid",
        "gen_random_uuid",
        "nextval",
        "dbms_random",
        "value",
        "crypt_gen_random",
        "uuid_generate_v4",
        "clock_timestamp",
        "timeofday",
    ];
    std::iter::once(node)
        .chain(node.descendants())
        .filter(|n| n.kind() == CALL_EXPR)
        .any(|c| call_name(c).is_some_and(|name| VOLATILE.contains(&name.as_str())))
}
