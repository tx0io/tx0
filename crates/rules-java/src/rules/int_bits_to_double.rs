use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::METHOD_CALL;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, one_line};
use crate::types::{names_class, type_of, unbox};

/// `Double.longBitsToDouble(bits)` with an `int` widens the `int` to a `long` first, with
/// its sign extended: the upper 32 bits are all zeros or all ones, and the result is a tiny
/// subnormal number or `NaN`, never the value the bits were meant to encode. A `float` in
/// 32 bits is decoded with `Float.intBitsToFloat`.
pub(crate) struct IntBitsToDouble(RuleInfo);

impl IntBitsToDouble {
    pub(crate) fn new() -> Self {
        Self(info(
            "int-bits-to-double",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`Double.longBitsToDouble` gets a 32-bit value, which it widens before decoding",
        ))
    }
}

impl Default for IntBitsToDouble {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IntBitsToDouble {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            if !call.named("longBitsToDouble") || call.arg_count() != 1 {
                continue;
            }
            if !call.receiver.is_some_and(|r| names_class(&scopes, r, "java.lang.Double")) {
                continue;
            }
            let Some(arg) = call.arguments().next() else { continue };
            if !type_of(&scopes, arg).map(unbox).is_some_and(crate::types::Type::is_int_like) {
                continue;
            }
            let text = one_line(cx, arg);
            cx.report(arg, format!("`{text}` has only 32 bits, which are widened before decoding"))
                .note("`Float.intBitsToFloat` decodes 32 bits")
                .emit();
        }
    }
}
