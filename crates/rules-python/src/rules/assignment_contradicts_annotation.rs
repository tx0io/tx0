use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ANN_ASSIGN_STMT, EQ};
use tx0_rule::{Context, Rule};

use crate::types::{fits, literal_type};

use super::info;

/// `count: int = "0"` declares one type and stores another, which type checkers reject and
/// which usually hides a quoting mistake. Only literals and plain builtin annotations are
/// compared, with the numeric promotions of the typing rules; `None` is left alone, as older
/// code uses it as an implicit optional.
pub(crate) struct AssignmentContradictsAnnotation(RuleInfo);

impl AssignmentContradictsAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "assignment-contradicts-annotation",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a variable annotated with a builtin type is assigned a literal of another type in the same statement",
        ))
    }
}

impl Default for AssignmentContradictsAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssignmentContradictsAnnotation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(':') {
            return;
        }
        for stmt in cx.nodes_of(ANN_ASSIGN_STMT) {
            if stmt.child_token(EQ).is_none() {
                continue;
            }
            let parts: Vec<_> = stmt.children().collect();
            let [target, annotation, value] = parts.as_slice() else { continue };
            if target.kind() != tx0_python::kind::NAME {
                continue;
            }
            let Ok(expected) = std::str::from_utf8(annotation.text()) else { continue };
            if !matches!(
                expected,
                "int" | "str" | "bool" | "float" | "bytes" | "list" | "dict" | "set" | "tuple" | "complex"
            ) {
                continue;
            }
            let Some(actual) = literal_type(*value) else { continue };
            if actual != "`None`" && !fits(actual, expected) {
                cx.report(*value, format!("this is {actual}, but the variable is annotated `{expected}`"))
                    .emit();
            }
        }
    }
}
