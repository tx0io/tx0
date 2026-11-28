use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ANN_ASSIGN_STMT, BLOCK, EQ};
use tx0_rule::{Context, Rule};

use crate::api::classes_based_on;

use super::info;

/// In Pydantic 2, `x: Optional[int]` or `x: int | None` only allows `None` as a value; the field
/// must still be given. Models written for Pydantic 1, where such fields defaulted to `None`,
/// then reject input that leaves them out. `= None` makes the field optional as meant.
pub(crate) struct OptionalFieldWithoutDefault(RuleInfo);

impl OptionalFieldWithoutDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "optional-field-without-default",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a Pydantic model field is annotated as optional but has no default, so it is still required",
        ))
    }
}

impl Default for OptionalFieldWithoutDefault {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OptionalFieldWithoutDefault {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("None") && !cx.text().contains("Optional") {
            return;
        }
        let mut scopes = None;
        for class in classes_based_on(cx, &mut scopes, &["pydantic.BaseModel", "pydantic.main.BaseModel"]) {
            let Some(body) = class.child(BLOCK) else { continue };
            for stmt in body.children().filter(|s| s.kind() == ANN_ASSIGN_STMT) {
                if stmt.child_token(EQ).is_some() {
                    continue;
                }
                let Some(annotation) = stmt.children().nth(1) else { continue };
                let text = annotation.text();
                let optional = text.starts_with(b"Optional[")
                    || text.starts_with(b"typing.Optional[")
                    || text.ends_with(b"| None")
                    || text.starts_with(b"None |");
                if optional {
                    cx.report(stmt, "an optional annotation without `= None` still makes the field required")
                        .emit();
                }
            }
        }
    }
}
