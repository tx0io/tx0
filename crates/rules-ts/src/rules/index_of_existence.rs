use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};
use tx0_ts::kind::{BINARY_EXPR, CALL_EXPR};

use super::{calls, info};
use crate::syntax::{Constant, constant, operation, unparen};

/// `list.indexOf(item) !== -1` asks for a position only to compare it with the value that
/// means "absent", where `list.includes(item)` asks the question directly. The comparisons
/// with `-1`, `>= 0` and `< 0` are easy to get subtly wrong, as with `> 0`.
///
/// Reported are calls of `indexOf` or `lastIndexOf` compared with `-1` by `===`, `!==`,
/// `==`, `!=` or `>`, or with `0` by `>=` or `<`. There is no fix: `includes` also finds
/// `NaN`, and the receiver may be an object other than an array or string.
///
/// Not reported in a file whose `package.json` names an older Node in `engines.node`:
/// `includes` is counted from Node 6.
pub(crate) struct IndexOfExistence(RuleInfo);

impl IndexOfExistence {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-of-existence",
            Tier::All,
            Level::Warning,
            &["style"],
            "the position from `indexOf` is compared only to learn whether an element is present",
        ))
    }
}

impl Default for IndexOfExistence {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IndexOfExistence {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PACKAGE)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::api_before(cx, (6, 0)) {
            return;
        }
        for comparison in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(comparison) else { continue };
            let left = unparen(op.left);
            if left.kind() != CALL_EXPR || !matches!(calls::name(left), Some(b"indexOf" | b"lastIndexOf")) {
                continue;
            }
            let Some(Constant::Number(n)) = constant(op.right) else { continue };
            let minus_one = (n + 1.0).abs() < f64::EPSILON;
            let zero = n.abs() < f64::EPSILON;
            let existence = match op.operator {
                "===" | "!==" | "==" | "!=" | ">" => minus_one,
                ">=" | "<" => zero,
                _ => false,
            };
            if existence {
                cx.report(
                    comparison,
                    "this compares a position only to test presence; `includes` asks directly",
                )
                .emit();
            }
        }
    }
}
