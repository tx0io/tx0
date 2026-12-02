use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, FUNCTION_DEF, MODULE, NAME, PARAMETERS, TYPE_PARAMS};
use tx0_rule::{Context, ProjectFile, Rule};

use crate::api::callee_last;
use crate::metrics::name_span;

use super::info;

/// `T = TypeVar("T")` at the top of a module and `def first(xs: list[T]) -> T` spread one
/// declaration over the file; `def first[T](xs: list[T]) -> T` keeps the parameter with the
/// function that uses it.
///
/// Reported only where the project requires Python 3.12 or later.
pub(crate) struct TypevarFunctionSignature(RuleInfo);

impl TypevarFunctionSignature {
    pub(crate) fn new() -> Self {
        Self(info(
            "typevar-function-signature",
            Tier::All,
            Level::Note,
            &["style"],
            "a function is made generic with a module-level `TypeVar`, where Python 3.12 declares type parameters in brackets after its name",
        ))
    }
}

impl Default for TypevarFunctionSignature {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypevarFunctionSignature {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PYTHON_PROJECT)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::version::at_least(cx, 12) {
            return;
        }
        if !cx.text_has("TypeVar") {
            return;
        }
        let mut variables: Vec<&[u8]> = Vec::new();
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            if stmt.parent().is_none_or(|p| p.kind() != MODULE) {
                continue;
            }
            let parts: Vec<_> = stmt.children().collect();
            if let [target, value] = parts.as_slice()
                && target.kind() == NAME
                && callee_last(*value) == Some(b"TypeVar")
            {
                variables.push(target.text());
            }
        }
        if variables.is_empty() {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            if def.child(TYPE_PARAMS).is_some() || crate::defs::class_of(def).is_some() {
                continue;
            }
            let Some(params) = def.child(PARAMETERS) else { continue };
            if params.descendants().any(|n| n.kind() == NAME && variables.contains(&n.text())) {
                cx.report_span(
                    name_span(def),
                    crate::symbol(def),
                    "type parameters can be declared as `def name[T](...)`",
                )
                .emit();
            }
        }
    }
}
