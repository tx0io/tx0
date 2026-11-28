use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ANN_ASSIGN_STMT, ASSIGN_STMT, LAMBDA_EXPR, NAME};
use tx0_rule::{Context, Rule};

use super::info;

/// `square = lambda x: x * x` makes a function whose name in tracebacks and `repr` is
/// `<lambda>`, and that cannot have a docstring or annotations. `def square(x): return x * x`
/// does the same with a proper name. Reported are assignments of a lambda to a single name;
/// lambdas passed as arguments or stored in containers and attributes are left alone.
pub(crate) struct LambdaAssignment(RuleInfo);

impl LambdaAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "lambda-assignment",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a lambda is assigned to a name where a `def` would give it that name",
        ))
    }
}

impl Default for LambdaAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LambdaAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [ASSIGN_STMT, ANN_ASSIGN_STMT] {
            for stmt in cx.nodes_of(kind) {
                let parts: Vec<_> = stmt.children().collect();
                let (Some(target), Some(value)) = (parts.first(), parts.last()) else { continue };
                let single = if kind == ASSIGN_STMT { parts.len() == 2 } else { parts.len() == 3 };
                if single && target.kind() == NAME && value.kind() == LAMBDA_EXPR {
                    found.push((*target, *value));
                }
            }
        }
        found.sort_by_key(|(t, _)| t.id());
        for (target, value) in found {
            let name = cx.text_of(target).to_owned();
            cx.report(
                value,
                format!("`{name}` holds a lambda; `def {name}(...)` gives the function its name"),
            )
            .emit();
        }
    }
}
