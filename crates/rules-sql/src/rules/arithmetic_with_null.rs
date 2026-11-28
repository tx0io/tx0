use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{BINARY_EXPR, MINUS, PERCENT, PIPE2, PLUS, SLASH, STAR};

use super::info;
use crate::syntax::{binary, dialect, is_null};

/// `price * NULL` or `'a' || NULL` is always NULL: arithmetic and concatenation with NULL
/// give NULL. The expression was probably meant to use `COALESCE` or another value.
///
/// Oracle, where `||` treats NULL as an empty string, and MySQL, where `||` means `OR` by
/// default, are left alone for `||`.
pub(crate) struct ArithmeticWithNull(RuleInfo);

impl ArithmeticWithNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "arithmetic-with-null",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an arithmetic or concatenation operand is the literal NULL, so the result is always NULL",
        ))
    }
}

impl Default for ArithmeticWithNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArithmeticWithNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let d = dialect(cx.tree().root());
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            let op = b.op.kind();
            let arithmetic = [PLUS, MINUS, STAR, SLASH, PERCENT].contains(&op);
            let concat = op == PIPE2 && d != Dialect::PlSql && d != Dialect::MySql;
            if !(arithmetic || concat) || !(is_null(b.left) || is_null(b.right)) {
                continue;
            }
            let op_text = String::from_utf8_lossy(b.op.text()).into_owned();
            super::report(cx, node, format!("`{op_text}` with NULL always gives NULL")).emit();
        }
    }
}
