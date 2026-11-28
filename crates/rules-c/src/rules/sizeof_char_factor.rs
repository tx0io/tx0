use tx0_c::kind::{BINARY_EXPR, CHAR_KW, SIZEOF_EXPR, STAR, TYPE_NAME};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `malloc(n * sizeof(char))`: `sizeof(char)` is 1 by definition, so the factor adds
/// nothing but the suggestion that it might be something else.
pub(crate) struct SizeofCharFactor(RuleInfo);

impl SizeofCharFactor {
    pub(crate) fn new() -> Self {
        Self(info(
            "sizeof-char-factor",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a size is multiplied by `sizeof(char)`, which is 1 by definition",
        ))
    }
}

impl Default for SizeofCharFactor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SizeofCharFactor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> =
            cx.nodes_of(BINARY_EXPR).filter(|e| operation(*e).is_some_and(|o| o.op() == STAR)).collect();
        for expr in found {
            let Some(op) = operation(expr) else { continue };
            let factor = [op.left, op.right].into_iter().map(unparen).find(|side| {
                side.kind() == SIZEOF_EXPR
                    && side.child(TYPE_NAME).is_some_and(|t| {
                        let tokens: Vec<_> = t.tokens().filter(|k| !k.text().is_empty()).collect();
                        tokens.len() == 1 && tokens[0].kind() == CHAR_KW
                    })
            });
            let Some(factor) = factor else { continue };
            if as_written(&scopes, expr) {
                cx.report(factor, "`sizeof(char)` is 1, so this factor does nothing").emit();
            }
        }
    }
}
