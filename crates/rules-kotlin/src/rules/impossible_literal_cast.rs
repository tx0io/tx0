use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `"42" as Int` does not parse the string: `as` checks the type of the object and throws
/// `ClassCastException` because a `String` is never an `Int`. `toInt()` converts.
pub(crate) struct ImpossibleLiteralCast(RuleInfo);

impl ImpossibleLiteralCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-cast-to-other-type",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a string literal is cast to a number type, or a number literal to `String`, which always fails",
        ))
    }
}

impl Default for ImpossibleLiteralCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImpossibleLiteralCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(AS_EXPR) {
            let Some(op) = operator(node) else { continue };
            if op.kind() != AS_KW {
                continue;
            }
            let Some((value, ty)) = operands(node) else { continue };
            let value = unparen(value);
            let Some(target) = type_name(ty) else { continue };
            let numeric = ["Int", "Long", "Short", "Byte", "Double", "Float", "Number", "Boolean", "Char"];
            let wrong = if value.kind() == STRING_TEMPLATE {
                numeric.contains(&target)
            } else {
                target == "String"
                    && is_literal(value, &[INT_LITERAL, FLOAT_LITERAL, TRUE_KW, FALSE_KW, CHAR_LITERAL])
            };
            if !wrong {
                continue;
            }
            cx.report(node, format!("`as {target}` always throws `ClassCastException` on this literal"))
                .note("`as` checks the type and converts nothing; use a conversion function such as `toInt()` or `toString()`")
                .emit();
        }
    }
}
