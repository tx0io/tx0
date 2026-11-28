use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{METHOD_DECL, RETURN_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{declared_name, enclosing_function};

/// `return $this->db;` in `__construct`: `new` always yields the object, and a value
/// returned by the constructor is dropped. The code usually meant to store the value in a
/// property.
pub(crate) struct ConstructorReturnValue(RuleInfo);

impl ConstructorReturnValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "constructor-return-value",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a constructor returns a value, which `new` drops",
        ))
    }
}

impl Rule for ConstructorReturnValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(RETURN_STMT) {
            if stmt.first_child().is_none() {
                continue;
            }
            let Some(function) = enclosing_function(stmt).filter(|f| f.kind() == METHOD_DECL) else {
                continue;
            };
            let is_constructor =
                declared_name(function).is_some_and(|n| n.text().eq_ignore_ascii_case(b"__construct"));
            if !is_constructor {
                continue;
            }
            cx.report(stmt, "the constructor returns a value")
                .note("`new` gives the object; the returned value is dropped")
                .emit();
        }
    }
}
