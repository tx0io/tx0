use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{AND_KW, BINARY_EXPR, EXCEPT_CLAUSE, OR_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{one_line, unparen};

/// `except ValueError or TypeError:` evaluates `ValueError or TypeError` first, which is
/// `ValueError`, so the handler catches only that one. A tuple, `except (ValueError,
/// TypeError):`, catches either.
pub(crate) struct ExceptJoinedTypes(RuleInfo);

impl ExceptJoinedTypes {
    pub(crate) fn new() -> Self {
        Self(info(
            "except-joined-types",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a handler's types are joined with `or` or `and`, so one class is matched",
        ))
    }
}

impl Default for ExceptJoinedTypes {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExceptJoinedTypes {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXCEPT_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(EXCEPT_CLAUSE) {
            let Some(types) = clause.first_child().map(unparen) else { continue };
            if types.kind() != BINARY_EXPR {
                continue;
            }
            let operator = if types.child_token(OR_KW).is_some() {
                "or"
            } else if types.child_token(AND_KW).is_some() {
                "and"
            } else {
                continue;
            };
            let text = one_line(cx, types);
            let caught = if operator == "or" { "the first" } else { "the last" };
            cx.report(types, format!("`{text}` is one exception type, {caught} of them, not all of them"))
                .note("list the types in a tuple to catch any of them")
                .emit();
        }
    }
}
