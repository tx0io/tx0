use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ASSIGN_EXPR, LITERAL};

use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::{Type, type_of};

/// `total += 0.5` on an `int` compiles, unlike `total = total + 0.5`, because compound
/// assignments cast their result: the fraction is dropped every time. The same goes for an
/// `int` added to a `short` or `byte`.
///
/// Reported is `+=`, `-=`, `*=` or `/=` with an integer variable on the left and a
/// floating-point value on the right, or a `byte`, `short` or `char` variable and an `int`
/// or `long` value that is not a constant.
pub(crate) struct NarrowingCompoundAssignment(RuleInfo);

impl NarrowingCompoundAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "narrowing-compound-assignment",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a compound assignment stores a wider value into a narrower variable, which casts it silently, dropping fractions or high bits",
        ))
    }
}

impl Default for NarrowingCompoundAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NarrowingCompoundAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !matches!(op.operator, "+=" | "-=" | "*=" | "/=") {
                continue;
            }
            let (Some(target), Some(value)) = (type_of(&scopes, op.left), type_of(&scopes, op.right)) else {
                continue;
            };
            let lossy = (matches!(target, Type::Int | Type::Long | Type::Short | Type::Byte | Type::Char)
                && value.is_floating())
                || (matches!(target, Type::Short | Type::Byte | Type::Char)
                    && matches!(value, Type::Int | Type::Long)
                    && unparen(op.right).kind() != LITERAL);
            if lossy {
                found.push(expr);
            }
        }
        for expr in found {
            cx.report(expr, "this compound assignment narrows the value silently").emit();
        }
    }
}
