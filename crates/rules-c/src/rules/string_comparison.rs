use tx0_c::kind::{BINARY_EXPR, EQ2, NEQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::{literal_string, one_line, operation, unparen};
use crate::types::{Derived, derivations};

/// `s == "yes"` and `a == b` for two arrays: `==` compares where the strings are, not what
/// they hold, so the comparison with a literal is false for any string read or built at
/// run time, and two different arrays are never equal. `strcmp` compares the characters.
///
/// Arrays count when both are declared in the file with their brackets in their own
/// declarators, and neither is a parameter, which would be a pointer.
pub(crate) struct StringComparison(RuleInfo);

impl StringComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-comparison",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "strings are compared with `==` or `!=`, which compares their addresses",
        ))
    }
}

impl Default for StringComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.op() != EQ2 && op.op() != NEQ {
                continue;
            }
            let (left, right) = (unparen(op.left), unparen(op.right));
            let literal = literal_string(left).is_some() || literal_string(right).is_some();
            let arrays = local_array(&scopes, left) && local_array(&scopes, right);
            if !(literal || arrays) || !as_written(&scopes, expr) {
                continue;
            }
            let what = if literal {
                let string = if literal_string(left).is_some() { left } else { right };
                format!("the comparison with {} compares addresses, not characters", one_line(cx, string))
            } else {
                "the arrays are compared by their addresses, not their contents".to_owned()
            };
            cx.report(expr, what)
                .note("`strcmp` compares the characters of two strings, `memcmp` the bytes of two arrays")
                .emit();
        }
    }
}

/// Whether an expression names an array declared in the file that is not a parameter.
fn local_array<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'a>) -> bool {
    scopes.decl_of(expr).is_some_and(|d| {
        d.is_object()
            && d.kind != DeclKind::Parameter
            && d.certain()
            && d.declarator.and_then(derivations).is_some_and(|x| x.first() == Some(&Derived::Array))
    })
}
