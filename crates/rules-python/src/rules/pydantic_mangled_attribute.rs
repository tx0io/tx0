use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ANN_ASSIGN_STMT, ASSIGN_STMT, BLOCK, NAME};
use tx0_rule::{Context, Rule};

use crate::api::classes_based_on;

use super::info;

/// Inside a class body, `__secret` is renamed to `_Model__secret` by name mangling, so Pydantic
/// neither treats it as a private attribute under the written name nor as a field, and access
/// from outside the class fails. A single underscore declares a private attribute.
pub(crate) struct PydanticMangledAttribute(RuleInfo);

impl PydanticMangledAttribute {
    pub(crate) fn new() -> Self {
        Self(info(
            "pydantic-mangled-attribute",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a Pydantic model declares an attribute whose name starts with two underscores, which Python renames",
        ))
    }
}

impl Default for PydanticMangledAttribute {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PydanticMangledAttribute {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("__") {
            return;
        }
        let mut scopes = None;
        for class in classes_based_on(cx, &mut scopes, &["pydantic.BaseModel", "pydantic.main.BaseModel"]) {
            let Some(body) = class.child(BLOCK) else { continue };
            for stmt in body.children().filter(|s| s.kind() == ANN_ASSIGN_STMT || s.kind() == ASSIGN_STMT) {
                let Some(target) = stmt.first_child().filter(|t| t.kind() == NAME) else { continue };
                let name = target.text();
                if name.starts_with(b"__") && !name.ends_with(b"__") {
                    cx.report(target, "two leading underscores make Python rename this attribute").emit();
                }
            }
        }
    }
}
