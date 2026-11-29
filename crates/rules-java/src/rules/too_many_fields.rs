use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{
    CLASS_BODY, CLASS_DECL, DECLARATOR, ENUM_BODY, ENUM_DECL, FIELD_DECL, FINAL_KW, NAME, STATIC_KW,
};
use tx0_rule::{Context, Rule};

use super::support::{has_modifier, info_with, limit, name_of};

/// A class with many fields keeps a lot of state, and its methods each touch a part of it:
/// often it is several classes in one.
///
/// Counted are the variables a class or enum declares in its fields, other than constants
/// (`static final` fields). A class above the parameter `max`, 20 by default, is reported.
pub(crate) struct TooManyFields(RuleInfo);

impl TooManyFields {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "too-many-fields",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "the number of fields of a class is above the limit",
            &[("max", ParamValue::Integer(20), "the most fields, other than constants, a class may declare")],
        ))
    }
}

impl Default for TooManyFields {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TooManyFields {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max");
        let mut found = Vec::new();
        for kind in [CLASS_DECL, ENUM_DECL] {
            for class in cx.nodes_of(kind) {
                let Some(body) = class.child(CLASS_BODY).or_else(|| class.child(ENUM_BODY)) else { continue };
                let count: usize = body
                    .children()
                    .filter(|m| {
                        m.kind() == FIELD_DECL && !(has_modifier(*m, STATIC_KW) && has_modifier(*m, FINAL_KW))
                    })
                    .map(|f| f.children().filter(|d| d.kind() == DECLARATOR).count())
                    .sum();
                if count > max {
                    found.push((class, count));
                }
            }
        }
        found.sort_by_key(|(c, _)| c.id());
        for (class, count) in found {
            let name = name_of(class).unwrap_or("this class").to_owned();
            cx.report(
                class.child(NAME).unwrap_or(class),
                format!("`{name}` declares {count} fields, more than {max}"),
            )
            .emit();
        }
    }
}
