use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::support::info_with;
use tx0_java::kind::{ABSTRACT_KW, CLASS_DECL, NAME};

/// Some teams mark abstract classes by name, as `AbstractParser` or `BaseHandler`, so that
/// the name says a class cannot be instantiated.
///
/// Reported is an abstract class whose name does not match the parameter `pattern`.
pub(crate) struct AbstractClassNaming(RuleInfo);

impl AbstractClassNaming {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "abstract-class-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the name of an abstract class does not match the naming pattern",
            &[(
                "pattern",
                ParamValue::String("(Abstract|Base)[A-Z][a-zA-Z0-9]*".to_owned()),
                "the regular expression a whole name must match",
            )],
        ))
    }
}

impl Default for AbstractClassNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AbstractClassNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names: Vec<_> = cx
            .nodes_of(CLASS_DECL)
            .filter(|c| crate::decl::has_modifier(*c, ABSTRACT_KW))
            .filter_map(|c| c.child(NAME))
            .collect();
        super::support::report_names(cx, "abstract class", names);
    }
}
