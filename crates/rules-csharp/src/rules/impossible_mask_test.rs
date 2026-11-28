use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule};

use crate::syntax::{int_value, one_line, operation, unparen};

use super::info;

/// `(flags & 4) == 2` is always false: after masking with 4, only bit 2 can be set, and 2 is
/// another bit. Likewise `(flags | 1) == 4` is always false, as the result always has bit 0
/// set. Such a test usually has the wrong mask or the wrong constant. The rule reports `==`
/// and `!=` between an integer literal and a value masked with an integer literal.
pub(crate) struct ImpossibleMaskTest(RuleInfo);

impl ImpossibleMaskTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "impossible-mask-test",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value masked with `&` or `|` is compared with a constant that the mask can never produce",
        ))
    }
}

impl Default for ImpossibleMaskTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImpossibleMaskTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let (masked, constant) = match (int_value(op.left), int_value(op.right)) {
                (None, Some(c)) => (op.left, c),
                (Some(c), None) => (op.right, c),
                _ => continue,
            };
            let Some(mask) = operation(unparen(masked)) else { continue };
            let Some(bits) = int_value(mask.right).or_else(|| int_value(mask.left)) else { continue };
            if constant < 0 || bits < 0 {
                continue;
            }
            let impossible = match mask.operator {
                "&" => constant & !bits != 0,
                "|" => bits & !constant != 0,
                _ => false,
            };
            if impossible {
                let shown = one_line(cx, expr);
                let answer = if op.operator == "==" { "false" } else { "true" };
                cx.report(expr, format!("`{shown}` is always {answer}: the mask cannot give that value"))
                    .emit();
            }
        }
    }
}
