use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BYTE_KW, CAST_EXPR, CHAR_KW, PRIMITIVE_TYPE};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{Call, one_line, unparen};

/// `(char) reader.read()` and `(byte) in.read()` convert the result before it can be
/// compared with -1, the value that means the end of the input. After the cast, the end
/// reads as the character `￿` or the byte -1, which is also a valid byte, so a loop
/// either never ends or stops in the middle of the data.
///
/// Reported are casts to `char` or `byte` applied directly to a `read()` without arguments.
pub(crate) struct UncheckedReadCast(RuleInfo);

impl UncheckedReadCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "unchecked-read-cast",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the result of `read()` is cast to `char` or `byte` before the end of input is checked",
        ))
    }
}

impl Default for UncheckedReadCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UncheckedReadCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CAST_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for cast in cx.nodes_of(CAST_EXPR) {
            let Some(ty) = cast.first_child().filter(|t| t.kind() == PRIMITIVE_TYPE) else { continue };
            let target = if ty.child_token(CHAR_KW).is_some() {
                "char"
            } else if ty.child_token(BYTE_KW).is_some() {
                "byte"
            } else {
                continue;
            };
            let Some(operand) = cast.children().nth(1).map(unparen) else { continue };
            let Some(call) = Call::of(operand) else { continue };
            if !call.named("read") || call.arg_count() != 0 || call.receiver.is_none() {
                continue;
            }
            let text = one_line(cx, operand);
            cx.report(cast, format!("`{text}` is cast to `{target}` before it is compared with -1"))
                .note("keep the result in an `int`, compare it with -1, and cast afterwards")
                .emit();
        }
    }
}
