use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BINARY_EXPR, CALL_EXPR, GT, INT, LITERAL, LT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{operator, unparen};

/// `strings.Index(s, sub) > 0`, which is false when `s` starts with `sub`. It is usually
/// meant to ask whether `s` contains `sub`, which is `>= 0` or `strings.Contains`.
///
/// The same holds for the other `Index` functions of `strings` and `bytes` that return
/// `-1` for no match, and for `0 < strings.Index(s, sub)`. Some code does mean "found,
/// but not at the start", so the rule is recommended rather than on by default.
pub(crate) struct StringsIndexGtZero(RuleInfo);

impl StringsIndexGtZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "strings-index-gt-zero",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the result of `strings.Index` is compared with `> 0`, which misses a match at the start",
        ))
    }
}

impl Default for StringsIndexGtZero {
    fn default() -> Self {
        Self::new()
    }
}

const INDEX: [&str; 5] = ["Index", "IndexAny", "IndexByte", "IndexFunc", "IndexRune"];

impl Rule for StringsIndexGtZero {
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
        for expr in cx.nodes_of(BINARY_EXPR) {
            let operands: Vec<SyntaxNode<'_>> = expr.children().map(unparen).collect();
            let call = match (operator(expr), operands.as_slice()) {
                (Some(op), [call, zero]) if op == GT && is_zero(*zero) => *call,
                (Some(op), [zero, call]) if op == LT && is_zero(*zero) => *call,
                _ => continue,
            };
            let Some(callee) = call.first_child().filter(|_| call.kind() == CALL_EXPR) else { continue };
            let Some((path, function)) = scopes.imported(callee) else { continue };
            if (path == b"strings" || path == b"bytes") && INDEX.iter().any(|f| f.as_bytes() == function) {
                let callee = cx.text_of(callee);
                cx.report(expr, format!("this is false when `{callee}` finds a match at index 0"))
                    .note("to test for a match, compare with `>= 0` or use `Contains`")
                    .emit();
            }
        }
    }
}

fn is_zero(expr: SyntaxNode<'_>) -> bool {
    expr.kind() == LITERAL && expr.child_token(INT).is_some_and(|t| t.text() == b"0")
}
