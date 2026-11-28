use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{one_line, operation, unparen};

/// `$ok = $a and $b;`: `and`, `or` and `xor` bind more loosely than `=`, so this assigns
/// `$a` and then combines the result with `$b`, which is dropped. `&&` or parentheses were
/// meant. The idiom `$f = fopen($p) or die(...)`, where the right side only reacts to
/// failure, is left alone: a right side that calls something, exits or throws is not
/// reported.
pub(crate) struct LowPrecedenceAssignment(RuleInfo);

impl LowPrecedenceAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "low-precedence-assignment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an assignment is combined with `and`, `or` or `xor`, which bind more loosely than `=`",
        ))
    }
}

/// Whether evaluating the expression can only produce a value: no call, exit or throw.
fn plain_value(node: SyntaxNode<'_>) -> bool {
    !node.descendants().any(|n| {
        matches!(
            n.kind(),
            CALL_EXPR
                | METHOD_CALL
                | STATIC_CALL
                | EXIT_EXPR
                | THROW_EXPR
                | NEW_EXPR
                | INCLUDE_EXPR
                | PRINT_EXPR
                | ASSIGN_EXPR
        )
    })
}

impl Rule for LowPrecedenceAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !matches!(op.op.kind(), AND_KW | OR_KW | XOR_KW) {
                continue;
            }
            let left = op.left;
            if left.kind() != ASSIGN_EXPR || left.child_tokens().next().is_none_or(|t| t.kind() != EQ) {
                continue;
            }
            if !plain_value(unparen(op.right)) {
                continue;
            }
            let operator = String::from_utf8_lossy(op.op.text()).to_ascii_lowercase();
            let target = left.first_child().map(|t| one_line(cx, t)).unwrap_or_default();
            cx.report(expr, format!("`{target}` gets only the left operand of `{operator}`"))
                .note(format!("`{operator}` binds more loosely than `=`; use `&&`, `||` or parentheses"))
                .emit();
        }
    }
}
