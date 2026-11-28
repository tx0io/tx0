use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_csharp::kind::{CLASS_DECL, METHOD_DECL, NAME, RECORD_DECL, STRUCT_DECL};
use tx0_rule::{Context, Rule};

use crate::syntax::{members, name_text};

use super::info;

/// A type with very many methods usually has several responsibilities, which makes it hard
/// to understand and to change one of them alone. The count includes methods, but not
/// properties, constructors or nested types; the maximum is the parameter `max_methods`, 35
/// by default.
pub(crate) struct ManyMethods(RuleInfo);

impl ManyMethods {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "many-methods",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a type declares more methods than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_methods".to_owned(),
            default: ParamValue::Integer(35),
            description: "the most methods a type may declare".to_owned(),
        }];
        Self(info)
    }
}

impl Default for ManyMethods {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManyMethods {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_methods")).unwrap_or(usize::MAX);
        for kind in [CLASS_DECL, STRUCT_DECL, RECORD_DECL] {
            for ty in cx.nodes_of(kind) {
                let count = members(ty).filter(|m| m.kind() == METHOD_DECL).count();
                if count > max {
                    let name = name_text(ty);
                    cx.report(
                        ty.child(NAME).unwrap_or(ty),
                        format!("`{name}` declares {count} methods, more than {max}"),
                    )
                    .emit();
                }
            }
        }
    }
}
