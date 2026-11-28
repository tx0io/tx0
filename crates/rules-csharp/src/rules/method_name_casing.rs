use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{EXTERN_KW, LOCAL_FUNCTION, METHOD_DECL, NAME};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_modifier, name_text};

use super::info;

/// .NET names methods, including local functions, in `PascalCase`. `extern` methods, which
/// carry the names of native functions, are left alone.
pub(crate) struct MethodNameCasing(RuleInfo);

impl MethodNameCasing {
    pub(crate) fn new() -> Self {
        Self(info(
            "method-name-casing",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a method's name starts with a lowercase letter",
        ))
    }
}

impl Default for MethodNameCasing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MethodNameCasing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(METHOD_DECL).chain(cx.nodes_of(LOCAL_FUNCTION)) {
            if has_modifier(decl, EXTERN_KW) {
                continue;
            }
            let name = name_text(decl);
            if name.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
                cx.report(
                    decl.child(NAME).unwrap_or(decl),
                    format!("the method `{name}` does not start with a capital letter"),
                )
                .emit();
            }
        }
    }
}
