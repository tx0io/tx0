use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{IDENT, PARAM};
use tx0_rule::{Context, Rule};

use crate::defs::{Params, class_of, decorated_with};

use super::info;

/// `self` and `cls` are conventions that every reader and many tools rely on to tell instance
/// methods from class methods at a glance. Static methods, metaclasses and nested functions
/// are left alone, as are names starting with an underscore.
pub(crate) struct FirstParameterName(RuleInfo);

impl FirstParameterName {
    pub(crate) fn new() -> Self {
        Self(info(
            "first-parameter-name",
            Tier::Strict,
            Level::Note,
            &["style"],
            "the first parameter of a method is not named `self`, or that of a class method not `cls`",
        ))
    }
}

impl Default for FirstParameterName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FirstParameterName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(tx0_python::kind::FUNCTION_DEF) {
            let Some(class) = class_of(def) else { continue };
            if decorated_with(def, &["staticmethod"]) {
                continue;
            }
            let meta = class
                .child(tx0_python::kind::ARG_LIST)
                .is_some_and(|a| a.children().any(|b| b.text() == b"type" || b.text().ends_with(b"Meta")));
            if meta {
                continue;
            }
            let Some(params) = Params::of(def) else { continue };
            let Some(first) = params.positional.first().filter(|p| p.kind() == PARAM) else { continue };
            let Some(token) = first.child_token(IDENT) else { continue };
            let name = token.text();
            let class_method = decorated_with(def, &["classmethod"])
                || matches!(
                    crate::defs::name(def),
                    Some(b"__new__" | b"__init_subclass__" | b"__class_getitem__")
                );
            let fits = if class_method {
                name.starts_with(b"cls") || matches!(name, b"mcs" | b"metacls")
            } else {
                matches!(name, b"self" | b"cls")
            };
            if !fits && !name.starts_with(b"_") {
                let expected = if class_method { "cls" } else { "self" };
                cx.report(*first, format!("the first parameter is conventionally named `{expected}`")).emit();
            }
        }
    }
}
