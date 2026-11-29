use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, SUBSCRIPT_EXPR, TUPLE_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::{Args, callee_last, last_name};

use super::info;

/// `SkipValidation` turns validation of the field off entirely, so constraints such as
/// `Field(gt=0)` or `max_length` placed next to it in `Annotated[...]` are silently ignored.
/// Either the constraints or the marker is a mistake.
pub(crate) struct UncheckedFieldConstraints(RuleInfo);

impl UncheckedFieldConstraints {
    pub(crate) fn new() -> Self {
        Self(info(
            "unchecked-field-constraints",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a Pydantic field is marked `SkipValidation` and also given constraints, which are then never checked",
        ))
    }
}

impl Default for UncheckedFieldConstraints {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UncheckedFieldConstraints {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("SkipValidation") {
            return;
        }
        for subscript in cx.nodes_of(SUBSCRIPT_EXPR) {
            let mut parts = subscript.children();
            let (Some(base), Some(items)) = (parts.next(), parts.next()) else { continue };
            if last_name(base) != Some(b"Annotated") || items.kind() != TUPLE_EXPR {
                continue;
            }
            let skips = items.children().any(|i| last_name(i) == Some(b"SkipValidation"));
            let constrained = items.children().any(|i| {
                i.kind() == CALL_EXPR
                    && callee_last(i) == Some(b"Field")
                    && Args::of(i).is_some_and(|a| {
                        a.keywords.iter().any(|(k, _)| {
                            matches!(
                                *k,
                                b"gt"
                                    | b"ge"
                                    | b"lt"
                                    | b"le"
                                    | b"min_length"
                                    | b"max_length"
                                    | b"pattern"
                                    | b"multiple_of"
                            )
                        })
                    })
            });
            if skips && constrained {
                cx.report(subscript, "`SkipValidation` turns off the constraints given next to it").emit();
            }
        }
    }
}
