use tx0_cpp::kind::{CLASS_SPEC, NAME, PARAM};

use crate::cxx::{class_members, class_name, segments};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Passing a derived object to a parameter of its base class type copies only the base part;
/// virtual calls inside the function then run the base versions. A reference or pointer keeps
/// the object whole. The class must be defined in the file.
pub(crate) struct PolymorphicParameterByValue(RuleInfo);

impl PolymorphicParameterByValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "polymorphic-parameter-by-value",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a parameter of a class type with virtual functions is taken by value, which slices objects of derived classes",
        ))
    }
}

impl Default for PolymorphicParameterByValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PolymorphicParameterByValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("virtual") {
            return;
        }
        let mut polymorphic: Vec<&[u8]> = Vec::new();
        for class in cx.nodes_of(CLASS_SPEC) {
            if class_members(class).iter().any(|m| m.function.is_some() && m.is_virtual()) {
                polymorphic.extend(class_name(class));
            }
        }
        if polymorphic.is_empty() {
            return;
        }
        for param in cx.nodes_of(PARAM) {
            let Some(type_name) =
                param.child(tx0_cpp::kind::SPECIFIERS).and_then(|s| s.child(tx0_cpp::kind::TYPEDEF_NAME))
            else {
                continue;
            };
            let by_value =
                param.children().filter(|c| c.kind() != tx0_cpp::kind::SPECIFIERS).all(|c| c.kind() == NAME);
            let Some(last) = segments(type_name).and_then(|s| s.last().copied()) else { continue };
            // Inside its own class, a parameter by value is a copy, as for copy-and-swap.
            let own_class = param
                .ancestors()
                .find(|a| a.kind() == CLASS_SPEC)
                .and_then(class_name)
                .is_some_and(|c| c == last);
            if !by_value
                || own_class
                || !polymorphic.contains(&last)
                || param.parent().is_none_or(|p| p.kind() != tx0_cpp::kind::PARAM_LIST)
            {
                continue;
            }
            let class = String::from_utf8_lossy(last);
            cx.report(
                param,
                format!(
                    "`{class}` has virtual functions and is taken by value here, which slices derived objects"
                ),
            )
            .note("take it by reference or pointer")
            .emit();
        }
    }
}
