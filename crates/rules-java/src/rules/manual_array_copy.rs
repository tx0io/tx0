use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{ARRAY_ACCESS, BLOCK, EXPR_STMT, FOR_STMT};

use crate::syntax::{operation, same_tokens, unparen};

/// `for (int i = 0; i < n; i++) target[i] = source[i];` copies one element per pass, where
/// `System.arraycopy` or `Arrays.copyOf` copy the block at once and say what happens.
///
/// Reported is a counting `for` loop whose only statement assigns `a[i] = b[i]`, with the
/// same counter on both sides.
pub(crate) struct ManualArrayCopy(RuleInfo);

impl ManualArrayCopy {
    pub(crate) fn new() -> Self {
        Self(info(
            "manual-array-copy",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "an array is copied element by element in a loop",
        ))
    }
}

impl Default for ManualArrayCopy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManualArrayCopy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(mut body) = stmt.children().last() else { continue };
            if body.kind() == BLOCK {
                let statements: Vec<_> = body.children().collect();
                let [only] = statements.as_slice() else { continue };
                body = *only;
            }
            if body.kind() != EXPR_STMT {
                continue;
            }
            let Some(op) = body.first_child().and_then(operation).filter(|o| o.operator == "=") else {
                continue;
            };
            let (left, right) = (unparen(op.left), unparen(op.right));
            if left.kind() != ARRAY_ACCESS || right.kind() != ARRAY_ACCESS {
                continue;
            }
            let same_index = matches!((left.children().nth(1), right.children().nth(1)), (Some(x), Some(y)) if same_tokens(x, y) && x.kind() == tx0_java::kind::NAME_REF);
            let distinct =
                !matches!((left.first_child(), right.first_child()), (Some(x), Some(y)) if same_tokens(x, y));
            if same_index && distinct {
                found.push((
                    body,
                    "this loop copies an array element by element; `System.arraycopy` does it at once",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
