use tx0_c::kind::{BINARY_EXPR, FOR_STMT, GT, GT_EQ, INDEX_EXPR, LT, LT_EQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::parts::{Direction, for_parts, stepped, text, wide_elements};
use super::sizeof_pointer_length::sizeof_operand;
use super::{as_written, info};
use crate::facts::refers_to;
use crate::scope::{DeclKind, Scopes};
use crate::syntax::{operation, unparen};

/// `int counts[16]; for (i = 0; i < sizeof counts; i++) counts[i] = 0;`: `sizeof` gives
/// the size of the array in bytes, 64 here, not its 16 elements, and the loop runs far past
/// the end. The count of elements is `sizeof counts / sizeof counts[0]`.
///
/// The loop must count up a variable that its condition compares with `sizeof` of an array
/// the file declares, not a parameter, and the body must index that array with the
/// variable. The elements must be wider than a byte as the declaration shows: integers of a
/// known width above eight bits, floating values, structs, unions, pointers or arrays.
pub(crate) struct ByteSizeAsLoopCount(RuleInfo);

impl ByteSizeAsLoopCount {
    pub(crate) fn new() -> Self {
        Self(info(
            "byte-size-as-loop-count",
            Tier::Strict,
            Level::Warning,
            &["bug", "security", "cwe-119"],
            "a loop over an array counts to its size in bytes, which is more than its number of elements",
        ))
    }
}

impl Default for ByteSizeAsLoopCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ByteSizeAsLoopCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT]).text(&["sizeof"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("sizeof") {
            return;
        }
        let scopes = Scopes::of(cx);
        let loops: Vec<_> = cx.nodes_of(FOR_STMT).collect();
        for stmt in loops {
            let Some(parts) = for_parts(stmt) else { continue };
            let (Some(condition), Some(step), Some(body)) = (parts.condition, parts.step, parts.body) else {
                continue;
            };
            let Some((counter, Direction::Up)) = stepped(&scopes, step) else { continue };
            let condition = unparen(condition);
            let Some(op) = operation(condition).filter(|_| condition.kind() == BINARY_EXPR) else { continue };
            let bound = match op.op() {
                k if (k == LT || k == LT_EQ) && refers_to(&scopes, unparen(op.left), counter) => op.right,
                k if (k == GT || k == GT_EQ) && refers_to(&scopes, unparen(op.right), counter) => op.left,
                _ => continue,
            };
            let Some(array) = sizeof_operand(bound).and_then(|o| scopes.decl_of(o)) else { continue };
            if !array.is_object() || array.kind == DeclKind::Parameter || !wide_elements(&array, false) {
                continue;
            }
            let indexed = body.descendants().find(|n| {
                n.kind() == INDEX_EXPR
                    && n.first_child().is_some_and(|b| refers_to(&scopes, unparen(b), array))
                    && n.children().nth(1).is_some_and(|i| refers_to(&scopes, unparen(i), counter))
            });
            let Some(indexed) = indexed else { continue };
            if !as_written(&scopes, stmt) {
                continue;
            }
            let name = text(array.name);
            cx.report(bound, format!("`sizeof {name}` counts the bytes of `{name}`, not its elements"))
                .label(indexed, "indexed with the counter here")
                .note(format!("count to `sizeof {name} / sizeof {name}[0]`"))
                .emit();
        }
    }
}
