use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{
    CLASS_BODY, CLASS_DECL, ENUM_BODY, ENUM_DECL, INTERFACE_DECL, METHOD_DECL, NAME, RECORD_DECL,
};
use tx0_rule::{Context, Rule};

use super::support::{info_with, limit, name_of};

/// A type with a great many methods offers too much in one place: callers have to find
/// their way through all of it, and changes to it touch many concerns.
///
/// Counted are the methods a class, interface, enum or record declares itself, without
/// constructors. A type above the parameter `max`, 40 by default, is reported.
pub(crate) struct TooManyMethods(RuleInfo);

impl TooManyMethods {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "too-many-methods",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "the number of methods of a type is above the limit",
            &[("max", ParamValue::Integer(40), "the most methods a type may declare")],
        ))
    }
}

impl Default for TooManyMethods {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TooManyMethods {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max");
        let mut found = Vec::new();
        for kind in [CLASS_DECL, INTERFACE_DECL, ENUM_DECL, RECORD_DECL] {
            for class in cx.nodes_of(kind) {
                let Some(body) = class.child(CLASS_BODY).or_else(|| class.child(ENUM_BODY)) else { continue };
                let count = body.children().filter(|m| m.kind() == METHOD_DECL).count();
                if count > max {
                    found.push((class, count));
                }
            }
        }
        found.sort_by_key(|(c, _)| c.id());
        for (class, count) in found {
            let name = name_of(class).unwrap_or("this type").to_owned();
            cx.report(
                class.child(NAME).unwrap_or(class),
                format!("`{name}` declares {count} methods, more than {max}"),
            )
            .emit();
        }
    }
}
