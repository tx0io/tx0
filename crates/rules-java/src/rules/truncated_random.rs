use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BYTE_KW, CAST_EXPR, CHAR_KW, INT_KW, LONG_KW, PRIMITIVE_TYPE, SHORT_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, one_line, unparen};
use crate::types::{Type, names_class, type_of};

/// `(int) Math.random()` is always 0: `Math.random()` returns a value from 0 up to but not
/// including 1, and the cast drops the fraction. The same holds for `nextDouble()` and
/// `nextFloat()` of a `Random`. The value is meant to be scaled first, as in
/// `(int) (Math.random() * n)`, or `nextInt(n)` is meant.
pub(crate) struct TruncatedRandom(RuleInfo);

impl TruncatedRandom {
    pub(crate) fn new() -> Self {
        Self(info(
            "truncated-random",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a random fraction below 1 is cast to an integer type, which always gives 0",
        ))
    }
}

impl Default for TruncatedRandom {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TruncatedRandom {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CAST_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for cast in cx.nodes_of(CAST_EXPR) {
            let Some(ty) = cast.first_child().filter(|t| t.kind() == PRIMITIVE_TYPE) else { continue };
            if !ty.child_tokens().any(|t| [INT_KW, LONG_KW, SHORT_KW, BYTE_KW, CHAR_KW].contains(&t.kind())) {
                continue;
            }
            let Some(operand) = cast.children().nth(1).map(unparen) else { continue };
            let Some(call) = Call::of(operand) else { continue };
            let Some(receiver) = call.receiver.filter(|_| call.arg_count() == 0) else { continue };
            let fraction = (call.named("random") && names_class(&scopes, receiver, "java.lang.Math"))
                || ((call.named("nextDouble") || call.named("nextFloat"))
                    && type_of(&scopes, receiver) == Some(Type::Class("java.util.Random")));
            if !fraction {
                continue;
            }
            let text = one_line(cx, operand);
            cx.report(cast, format!("casting `{text}` to an integer always gives 0"))
                .note("the value is below 1; scale it before the cast, or use `nextInt(bound)`")
                .emit();
        }
    }
}
