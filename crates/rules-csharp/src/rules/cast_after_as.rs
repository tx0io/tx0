use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{AS_EXPR, ELEMENT_ACCESS, MEMBER_ACCESS, PAREN_EXPR, QUESTION};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::one_line;

/// `(shape as Circle).Radius` throws `NullReferenceException` when `shape` is not a circle,
/// which hides what went wrong. A cast, `((Circle)shape).Radius`, fails with a message that
/// names the types; a pattern, `shape is Circle c`, handles the other case.
pub(crate) struct CastAfterAs(RuleInfo);

impl CastAfterAs {
    pub(crate) fn new() -> Self {
        Self(info(
            "cast-after-as",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the result of `as` is used directly, which throws `NullReferenceException` instead of a clear cast error",
        ))
    }
}

impl Default for CastAfterAs {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CastAfterAs {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for paren in cx.nodes_of(PAREN_EXPR) {
            let Some(inner) = paren.first_child() else { continue };
            if inner.kind() != AS_EXPR {
                continue;
            }
            let Some(parent) = paren.parent() else { continue };
            let dereferenced = (parent.kind() == MEMBER_ACCESS || parent.kind() == ELEMENT_ACCESS)
                && parent.first_child().is_some_and(|c| c.id() == paren.id())
                && !parent.child_tokens().any(|t| t.kind() == QUESTION);
            if dereferenced {
                let shown = one_line(cx, inner);
                cx.report(paren, format!("`{shown}` is used without a null check"))
                    .note("cast, or test with a pattern")
                    .emit();
            }
        }
    }
}
