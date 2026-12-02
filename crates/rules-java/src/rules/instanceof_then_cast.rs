use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{AMP2, BINARY_EXPR, CAST_EXPR, IF_STMT, INSTANCEOF_EXPR, TYPE_PATTERN};
use tx0_syntax::SyntaxNode;

use crate::syntax::{same_tokens, unparen};

/// `if (shape instanceof Circle) { Circle c = (Circle) shape; ... }` names the type twice and
/// keeps a cast that must agree with the test. A type pattern, `shape instanceof Circle c`,
/// tests and binds at once.
///
/// Reported is a cast to the type of an `instanceof` test without a pattern, of the same
/// variable or `this` field, in the branch the test guards: the `then` branch of the `if`,
/// or the right operand of `&&`.
///
/// Not reported where the build file names a Java before 16.
pub(crate) struct InstanceofThenCast(RuleInfo);

impl InstanceofThenCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "instanceof-then-cast",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a value is tested with `instanceof` and then cast to the same type, where a type pattern binds it in one step",
        ))
    }
}

impl Default for InstanceofThenCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InstanceofThenCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::before(cx, 16) {
            return;
        }
        let mut found = Vec::new();
        for cast in cx.nodes_of(CAST_EXPR) {
            let Some(ty) = cast.first_child() else { continue };
            let Some(operand) = cast.children().nth(1).map(unparen) else { continue };
            if operand.kind() != tx0_java::kind::NAME_REF && operand.kind() != tx0_java::kind::FIELD_ACCESS {
                continue;
            }
            let mut child = cast;
            for ancestor in cast.ancestors() {
                if crate::syntax::is_body(ancestor) {
                    break;
                }
                let guarded = (ancestor.kind() == IF_STMT
                    || (ancestor.kind() == BINARY_EXPR && ancestor.child_token(AMP2).is_some()))
                    && ancestor.children().nth(1) == Some(child);
                let guard = if guarded { ancestor.first_child() } else { None };
                if guard.is_some_and(|g| tests(g, operand, ty)) {
                    found.push(cast);
                    break;
                }
                child = ancestor;
            }
        }
        for cast in found {
            cx.report(cast, "this cast repeats an `instanceof` test; a type pattern would bind the value")
                .emit();
        }
    }
}

/// Whether a condition, through `&&`, tests `operand instanceof ty` without a pattern.
fn tests(condition: SyntaxNode<'_>, operand: SyntaxNode<'_>, ty: SyntaxNode<'_>) -> bool {
    let condition = unparen(condition);
    if condition.kind() == BINARY_EXPR && condition.child_token(AMP2).is_some() {
        return condition.children().any(|c| tests(c, operand, ty));
    }
    if condition.kind() != INSTANCEOF_EXPR {
        return false;
    }
    let mut parts = condition.children();
    let (Some(tested), Some(tested_ty)) = (parts.next(), parts.next()) else { return false };
    tested_ty.kind() != TYPE_PATTERN && same_tokens(unparen(tested), operand) && same_tokens(tested_ty, ty)
}
