use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, BLOCK, EQ, EXPR_LIST, FOR_STMT, INDEX_EXPR, NAME, RANGE_CLAUSE};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, is_builtin_call, statements, unparen};

/// `for i := range src { dst[i] = src[i] }` copies one element at a time what the builtin
/// `copy(dst, src)` copies in one call, and `for _, x := range src { dst = append(dst, x) }`
/// appends one at a time what `append(dst, src...)` appends at once.
///
/// Reported is a `range` loop over a variable whose body is the single statement
/// `dst[i] = src[i]` with the loop's index, or `dst = append(dst, x)` with the loop's
/// value and no index.
pub(crate) struct ManualCopyLoop(RuleInfo);

impl ManualCopyLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "manual-copy-loop",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a loop copies or appends a slice element by element, which `copy` or `append` does in one call",
        ))
    }
}

impl Default for ManualCopyLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManualCopyLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(clause) = stmt.child(RANGE_CLAUSE) else { continue };
            let Some(over) = clause.children().last().map(unparen).filter(|o| o.kind() == NAME) else {
                continue;
            };
            let vars: Vec<&[u8]> = clause
                .children()
                .find(|c| c.kind() == EXPR_LIST)
                .map(|l| l.children().map(tx0_syntax::SyntaxNode::text).collect())
                .unwrap_or_default();
            let Some(body) = stmt.child(BLOCK) else { continue };
            let [only] = statements(body)[..] else { continue };
            if only.kind() != ASSIGN_STMT || only.child_token(EQ).is_none() {
                continue;
            }
            let sides: Vec<_> = only.children().collect();
            let [target, value] = sides[..] else { continue };
            let (Some(target), Some(value)) =
                (target.first_child().map(unparen), value.first_child().map(unparen))
            else {
                continue;
            };
            let message = match vars[..] {
                [index] if index != b"_" => {
                    let indexed = |e: tx0_syntax::SyntaxNode<'_>, base: Option<&[u8]>| {
                        e.kind() == INDEX_EXPR
                            && e.children().nth(1).is_some_and(|i| i.text() == index)
                            && base.is_none_or(|b| e.first_child().is_some_and(|x| x.text() == b))
                    };
                    let dst = target.first_child().map(tx0_syntax::SyntaxNode::text);
                    if !indexed(target, None)
                        || !indexed(value, Some(over.text()))
                        || dst == Some(over.text())
                    {
                        continue;
                    }
                    "the loop copies element by element; `copy` does it in one call"
                }
                [b"_", element] => {
                    if !is_builtin_call(&scopes, value, "append") {
                        continue;
                    }
                    let args = arguments(value);
                    let [base, item] = args[..] else { continue };
                    if base.text() != target.text() || item.text() != element || target.text() == over.text()
                    {
                        continue;
                    }
                    "the loop appends element by element; `append(dst, src...)` does it in one call"
                }
                _ => continue,
            };
            cx.report(clause, message).emit();
        }
    }
}
