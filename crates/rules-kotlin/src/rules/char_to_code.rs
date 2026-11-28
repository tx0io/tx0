use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `'7'.toInt()` is 55, the character's code, not 7. The conversion functions of `Char` are
/// deprecated for that reason: `code` gives the code and `digitToInt()` the digit.
pub(crate) struct CharToCode(RuleInfo);

impl CharToCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "char-literal-to-number",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a character literal is converted with `toInt()` or a similar deprecated function, which gives its code, not its digit",
        ))
    }
}

impl Default for CharToCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CharToCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !matches!(name, "toInt" | "toLong" | "toShort" | "toByte") || call.arg_count() != 0 {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            if call.callee.kind() != DOT_EXPR || !is_literal(receiver, &[CHAR_LITERAL]) {
                continue;
            }
            let replacement = if name == "toInt" {
                format!("{}.code", text(receiver))
            } else {
                format!("{}.code.{name}()", text(receiver))
            };
            cx.report(node, format!("`{name}()` gives the code of `{}`, not a digit", text(receiver)))
                .note("use `code` for the code or `digitToInt()` for the digit")
                .fix(Applicability::Safe, "use `code`", vec![tx0_rule::replace(node, replacement)])
                .emit();
        }
    }
}
