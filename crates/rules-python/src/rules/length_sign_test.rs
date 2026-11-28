use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, COMPARE_EXPR, GT, GT_EQ, LITERAL, LT, LT_EQ};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use super::world_writable_mode::int_value;
use crate::scope::Scopes;
use crate::syntax::{one_line, unparen};

/// `len(items) < 0`, `len(items) >= 0`: a length is never negative, so the first is always
/// false and the second always true. The test was likely meant as `== 0` or `> 0`.
pub(crate) struct LengthSignTest(RuleInfo);

impl LengthSignTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "length-sign-test",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the result of `len` is tested for being negative, which it never is",
        ))
    }
}

impl Default for LengthSignTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LengthSignTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPARE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for compare in cx.nodes_of(COMPARE_EXPR) {
            let elements: Vec<Element<'_>> = compare.elements().collect();
            let [Element::Node(left), Element::Token(op), Element::Node(right)] = elements.as_slice() else {
                continue;
            };
            let (left, right) = (unparen(*left), unparen(*right));
            // `len(x) OP 0` with the length on the left, else mirrored.
            let (length, op) = if is_zero(right) {
                (left, op.kind())
            } else if is_zero(left) {
                let mirrored = match op.kind() {
                    k if k == LT => GT,
                    k if k == GT => LT,
                    k if k == LT_EQ => GT_EQ,
                    k if k == GT_EQ => LT_EQ,
                    k => k,
                };
                (right, mirrored)
            } else {
                continue;
            };
            let always = match op {
                k if k == LT => "false",
                k if k == GT_EQ => "true",
                _ => continue,
            };
            if length.kind() != CALL_EXPR {
                continue;
            }
            let Some(callee) = length.first_child() else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if scopes.builtin(callee) != Some("len") {
                continue;
            }
            let text = one_line(cx, compare);
            cx.report(compare, format!("`{text}` is always {always}, since a length is never negative"))
                .emit();
        }
    }
}

fn is_zero(node: SyntaxNode<'_>) -> bool {
    node.kind() == LITERAL && int_value(node) == Some(0)
}
