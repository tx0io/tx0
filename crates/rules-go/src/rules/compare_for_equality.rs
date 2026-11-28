use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, EQ_EQ};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, int_value, operator, unparen};

/// `strings.Compare(a, b) == 0` is `a == b` said the long way, and the `strings` package
/// documents that `Compare` exists only for symmetry with `bytes`. For byte slices,
/// `bytes.Equal(a, b)` says what is meant and stops at the first difference without
/// working out an order.
///
/// The call must be `Compare` of `strings` or `bytes`, resolved through the imports,
/// compared with `==` or `!=` to the literal `0`. The fix writes `==`, `!=` or
/// `bytes.Equal` and is safe.
pub(crate) struct CompareForEquality(RuleInfo);

impl CompareForEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "compare-for-equality",
            Tier::Strict,
            Level::Warning,
            &["style", "performance"],
            "the three-way `Compare` of `strings` or `bytes` is used only to test equality",
        ))
    }
}

impl Default for CompareForEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CompareForEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR]).imports(&["strings", "bytes"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"strings") && !scope::imports(tree, b"bytes") {
            return;
        }
        let scopes = Scopes::of(cx);
        for compare in cx.nodes_of(BINARY_EXPR) {
            let equal = match operator(compare) {
                Some(k) if k == EQ_EQ => true,
                Some(k) if k == BANG_EQ => false,
                _ => continue,
            };
            let operands: Vec<_> = compare.children().map(unparen).collect();
            let [left, right] = operands.as_slice() else { continue };
            let call = if int_value(*right) == Some(0) {
                *left
            } else if int_value(*left) == Some(0) {
                *right
            } else {
                continue;
            };
            let Some((package @ (b"strings" | b"bytes"), b"Compare")) = called(&scopes, call) else {
                continue;
            };
            let args = arguments(call);
            let [a, b] = args.as_slice() else { continue };
            let (a, b) = (cx.text_of(*a), cx.text_of(*b));
            let rewritten = if package == b"strings" {
                format!("{a} {} {b}", if equal { "==" } else { "!=" })
            } else {
                let Some(qualifier) = call.first_child().and_then(tx0_syntax::SyntaxNode::first_child) else {
                    continue;
                };
                format!("{}{}.Equal({a}, {b})", if equal { "" } else { "!" }, cx.text_of(qualifier))
            };
            cx.report(compare, format!("this can be written as `{rewritten}`"))
                .fix(
                    Applicability::Safe,
                    "test equality directly",
                    vec![replace(compare, rewritten.as_str())],
                )
                .emit();
        }
    }
}
