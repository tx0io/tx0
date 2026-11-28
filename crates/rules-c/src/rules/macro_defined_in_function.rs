use tx0_c::kind::{COMPOUND_STMT, DEFINE_DIRECTIVE, NAME, UNDEF_DIRECTIVE};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `#define STEP 4` inside a function: a macro has no block scope, so the name stays
/// defined to the end of the file, for every function after this one, although it reads
/// as local.
pub(crate) struct MacroDefinedInFunction(RuleInfo);

impl MacroDefinedInFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "macro-defined-in-function",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a macro is defined or removed inside the body of a function",
        ))
    }
}

impl Default for MacroDefinedInFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MacroDefinedInFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [DEFINE_DIRECTIVE, UNDEF_DIRECTIVE] {
            let found: Vec<_> =
                cx.nodes_of(kind).filter(|d| d.ancestors().any(|a| a.kind() == COMPOUND_STMT)).collect();
            for directive in found {
                let Some(name) = directive.child(NAME) else { continue };
                let text = String::from_utf8_lossy(name.text()).into_owned();
                cx.report(
                    directive,
                    format!("`{text}` is defined in a function but stays defined to the end of the file"),
                )
                .emit();
            }
        }
    }
}
