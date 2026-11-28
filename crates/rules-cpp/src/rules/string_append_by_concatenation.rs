use tx0_cpp::kind::{ASSIGN_EXPR, EQ, PLUS};
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::{string_variable, text};
use crate::scope::Scopes;
use crate::syntax::{operation, same_tokens, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `s = s + x` makes a temporary holding a copy of `s` followed by `x` and assigns it back;
/// `s += x` appends in place and reuses the capacity. The fix rewrites the assignment.
pub(crate) struct StringAppendByConcatenation(RuleInfo);

impl StringAppendByConcatenation {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-append-by-concatenation",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a string is extended with `s = s + x`, which builds a new string and copies `s` into it",
        ))
    }
}

impl Default for StringAppendByConcatenation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringAppendByConcatenation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('+') {
            return;
        }
        let scopes = Scopes::of(cx);
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|o| o.op() == EQ) else { continue };
            let right = unparen(op.right);
            let Some(sum) =
                operation(right).filter(|o| o.op() == PLUS && right.kind() == tx0_cpp::kind::BINARY_EXPR)
            else {
                continue;
            };
            if !same_tokens(unparen(sum.left), unparen(op.left)) || !string_variable(cx, &scopes, op.left) {
                continue;
            }
            let target = text(cx, op.left);
            let rest = cx.text_of(sum.right).to_owned();
            let range = assign.text_range();
            cx.report(assign, format!("`{target}` is copied to append to it"))
                .fix(
                    Applicability::Safe,
                    "append with `+=`",
                    vec![Edit {
                        span: Span::new(range.start, range.end),
                        replacement: format!("{target} += {rest}"),
                    }],
                )
                .emit();
        }
    }
}
