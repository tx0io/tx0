use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_csharp::kind::{
    CONSTRUCTOR_DECL, DELEGATE_DECL, EXPLICIT_INTERFACE, EXTERN_KW, LOCAL_FUNCTION, METHOD_DECL, OVERRIDE_KW,
    PARAM, PARAM_LIST,
};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{has_modifier, name_text};

/// Many parameters make every call hard to read and easy to get wrong in order; they often
/// travel together and belong in a type of their own. Overrides and explicit interface
/// implementations, whose signatures are given, are left alone, and so are `extern` methods.
/// The maximum is the parameter `max_parameters`, 7 by default.
pub(crate) struct LongParameterList(RuleInfo);

impl LongParameterList {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "long-parameter-list",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a method or constructor has more parameters than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_parameters".to_owned(),
            default: ParamValue::Integer(7),
            description: "the most parameters a method may have".to_owned(),
        }];
        Self(info)
    }
}

impl Default for LongParameterList {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongParameterList {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_parameters")).unwrap_or(usize::MAX);
        for kind in [METHOD_DECL, CONSTRUCTOR_DECL, LOCAL_FUNCTION, DELEGATE_DECL] {
            for decl in cx.nodes_of(kind) {
                if has_modifier(decl, OVERRIDE_KW)
                    || has_modifier(decl, EXTERN_KW)
                    || decl.child(EXPLICIT_INTERFACE).is_some()
                {
                    continue;
                }
                let count =
                    decl.child(PARAM_LIST).map_or(0, |l| l.children().filter(|p| p.kind() == PARAM).count());
                if count > max {
                    let name = name_text(decl);
                    cx.report(
                        decl.child(PARAM_LIST).unwrap_or(decl),
                        format!("`{name}` has {count} parameters, more than {max}"),
                    )
                    .emit();
                }
            }
        }
    }
}
