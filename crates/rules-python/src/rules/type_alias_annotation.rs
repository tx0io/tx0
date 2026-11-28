use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::ANN_ASSIGN_STMT;
use tx0_rule::{Context, Rule};

use crate::api::last_name;

use super::info;

/// `Vector: TypeAlias = list[float]` marks an assignment as an alias by annotation;
/// `type Vector = list[float]` is the statement made for it, evaluated lazily and able to take
/// type parameters.
pub(crate) struct TypeAliasAnnotation(RuleInfo);

impl TypeAliasAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "type-alias-annotation",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a type alias is declared with a `TypeAlias` annotation, where Python 3.12 has the `type` statement",
        ))
    }
}

impl Default for TypeAliasAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeAliasAnnotation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("TypeAlias") {
            return;
        }
        for stmt in cx.nodes_of(ANN_ASSIGN_STMT) {
            if let Some(annotation) = stmt.children().nth(1).filter(|a| last_name(*a) == Some(b"TypeAlias")) {
                cx.report(annotation, "the `type` statement declares this alias directly").emit();
            }
        }
    }
}
