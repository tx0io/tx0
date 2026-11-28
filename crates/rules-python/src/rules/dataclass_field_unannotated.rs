use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, BLOCK, CLASS_DEF, NAME};
use tx0_rule::{Context, Rule};

use crate::api::callee_last;
use crate::defs::decorated_with;

use super::info;

/// Dataclasses turn only annotated class attributes into fields. `items = field(default_factory=list)`
/// without an annotation leaves a `Field` object that the decorator rejects with "is a field but
/// has no type annotation".
pub(crate) struct DataclassFieldUnannotated(RuleInfo);

impl DataclassFieldUnannotated {
    pub(crate) fn new() -> Self {
        Self(info(
            "dataclass-field-unannotated",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a dataclass assigns `field(...)` to a name without an annotation, which raises `TypeError` when the class is defined",
        ))
    }
}

impl Default for DataclassFieldUnannotated {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DataclassFieldUnannotated {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("dataclass") || !cx.text().contains("field(") {
            return;
        }
        for class in cx.nodes_of(CLASS_DEF) {
            if !decorated_with(class, &["dataclass"]) {
                continue;
            }
            let Some(body) = class.child(BLOCK) else { continue };
            for stmt in body.children().filter(|s| s.kind() == ASSIGN_STMT) {
                let parts: Vec<_> = stmt.children().collect();
                if let [target, value] = parts.as_slice()
                    && target.kind() == NAME
                    && callee_last(*value) == Some(b"field")
                {
                    cx.report(*target, "a dataclass field needs an annotation").emit();
                }
            }
        }
    }
}
