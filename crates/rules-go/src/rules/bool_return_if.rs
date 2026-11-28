use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, IF_STMT, RETURN_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{If, statements, unparen};

/// ```go
/// if strings.HasPrefix(s, "#") {
///     return true
/// }
/// return false
/// ```
/// The function returns the condition itself, which `return strings.HasPrefix(s, "#")`
/// says in one line.
///
/// Reported is an `if` without `else` and without an init statement whose body is only
/// `return true` or `return false`, followed in the same block by `return` of the other
/// value.
pub(crate) struct BoolReturnIf(RuleInfo);

impl BoolReturnIf {
    pub(crate) fn new() -> Self {
        Self(info(
            "bool-return-if",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `if` returns `true` or `false` where the condition could be returned",
        ))
    }
}

impl Default for BoolReturnIf {
    fn default() -> Self {
        Self::new()
    }
}

/// The boolean that a statement returns, if it is `return true` or `return false`.
fn returns_bool(scopes: &Scopes<'_>, stmt: SyntaxNode<'_>) -> Option<bool> {
    if stmt.kind() != RETURN_STMT {
        return None;
    }
    let list = stmt.first_child()?;
    let mut values = list.children();
    let value = unparen(values.next()?);
    if values.next().is_some() {
        return None;
    }
    match scopes.resolve(value) {
        Target::Builtin("true") => Some(true),
        Target::Builtin("false") => Some(false),
        _ => None,
    }
}

impl Rule for BoolReturnIf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("return true") && !cx.text().contains("return false") {
            return;
        }
        let scopes = Scopes::of(cx);
        for block in cx.nodes_of(BLOCK) {
            let stmts = statements(block);
            for pair in stmts.windows(2) {
                let [first, second] = pair else { continue };
                if first.kind() != IF_STMT {
                    continue;
                }
                let Some(parts) = If::of(*first) else { continue };
                if parts.init.is_some() || parts.otherwise.is_some() {
                    continue;
                }
                let [only] = statements(parts.then)[..] else { continue };
                let (Some(inner), Some(after)) =
                    (returns_bool(&scopes, only), returns_bool(&scopes, *second))
                else {
                    continue;
                };
                if inner != after {
                    let shown = if inner { "the condition" } else { "the negated condition" };
                    cx.report(
                        parts.condition,
                        format!("this returns {shown}, which can be returned directly"),
                    )
                    .emit();
                }
            }
        }
    }
}
