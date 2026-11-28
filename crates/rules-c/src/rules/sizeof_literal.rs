use tx0_c::kind::{CHAR_LITERAL, INT_LITERAL, SIZEOF_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{literal_token, unparen};

/// `sizeof('x')` or `sizeof(256)`: in C a character constant has type `int`, so the first
/// is the size of an `int`, not 1, and the second is the size of the literal's type, not a
/// number of bytes it stands for. A type, a variable or the number itself was meant.
pub(crate) struct SizeofLiteral(RuleInfo);

impl SizeofLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "sizeof-literal",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`sizeof` is applied to a character or integer constant, which gives the size of its type",
        ))
    }
}

impl Default for SizeofLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SizeofLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SIZEOF_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(SIZEOF_EXPR) {
            let Some(operand) = expr.first_child().map(unparen) else { continue };
            let Some(token) = literal_token(operand) else { continue };
            let message = if token.kind() == CHAR_LITERAL {
                "a character constant is an `int` in C, so this is the size of an `int`, not 1"
            } else if token.kind() == INT_LITERAL {
                "this is the size of the literal's type, not the number it is"
            } else {
                continue;
            };
            if !as_written(&scopes, expr) {
                continue;
            }
            cx.report(expr, message).emit();
        }
    }
}
