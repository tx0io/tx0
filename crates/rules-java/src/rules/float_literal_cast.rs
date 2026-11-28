use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_java::kind::{CAST_EXPR, FLOAT_KW, FLOAT_LITERAL, LITERAL, PRIMITIVE_TYPE};
use tx0_rule::replace;

use crate::syntax::unparen;

/// `(float) 0.5` writes a `double` and converts it, where `0.5f` is the `float` itself.
///
/// Reported is a cast to `float` of a floating-point literal without a suffix. The fix
/// writes the literal with `f`.
pub(crate) struct FloatLiteralCast(RuleInfo);

impl FloatLiteralCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "float-literal-cast",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a double literal is cast to float instead of being written as a float literal",
        ))
    }
}

impl Default for FloatLiteralCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FloatLiteralCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CAST_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for cast in cx.nodes_of(CAST_EXPR) {
            let is_float = cast
                .first_child()
                .is_some_and(|t| t.kind() == PRIMITIVE_TYPE && t.child_token(FLOAT_KW).is_some());
            let Some(operand) = cast.children().nth(1).map(unparen) else { continue };
            let Some(token) =
                operand.first_token().filter(|t| operand.kind() == LITERAL && t.kind() == FLOAT_LITERAL)
            else {
                continue;
            };
            let text = String::from_utf8_lossy(token.text()).into_owned();
            let suffixed =
                text.ends_with(['f', 'F', 'd', 'D']) || text.starts_with("0x") || text.starts_with("0X");
            if is_float && !suffixed {
                found.push((cast, format!("{text}f")));
            }
        }
        for (cast, literal) in found {
            cx.report(
                cast,
                format!("this cast converts a `double` literal; `{literal}` is the `float` itself"),
            )
            .fix(Applicability::Safe, "write a float literal", vec![replace(cast, literal)])
            .emit();
        }
    }
}
