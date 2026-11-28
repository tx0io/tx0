use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, PIPE_PIPE};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::comparison::{chain_root, pairs};
use crate::scope::Scopes;
use crate::syntax::one_line;

/// `if s != "a" || s != "b"`: every value differs from at least one of two different
/// constants, so the condition holds whatever `s` is. `&&` was meant, to test that `s` is
/// neither.
///
/// Reported are chains of `||` in which the same expression, without calls or receives,
/// is compared with `!=` to two different constants: integer literals or constant strings.
pub(crate) struct AlwaysTrueInequality(RuleInfo);

impl AlwaysTrueInequality {
    pub(crate) fn new() -> Self {
        Self(info(
            "always-true-inequality",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value is tested to differ from one constant or another, which every value does",
        ))
    }
}

impl Default for AlwaysTrueInequality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AlwaysTrueInequality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !chain_root(expr, PIPE_PIPE) {
                continue;
            }
            for (a, b) in pairs(&scopes, expr, PIPE_PIPE) {
                if a.op != BANG_EQ || b.op != BANG_EQ || a.constant == b.constant {
                    continue;
                }
                let subject = one_line(cx, a.subject);
                cx.report(
                    expr,
                    format!(
                        "`{subject}` always differs from one of the two constants, so this is always true"
                    ),
                )
                .note("`&&` tests that it is neither")
                .emit();
                break;
            }
        }
    }
}
