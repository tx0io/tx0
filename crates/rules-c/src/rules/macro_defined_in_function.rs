use tx0_c::kind::{COMPOUND_STMT, DEFINE_DIRECTIVE, FUNCTION_DEF, NAME, UNDEF_DIRECTIVE};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `#define STEP 4` inside a function: a macro has no block scope, so the name stays
/// defined to the end of the file, for every function after this one, although it reads
/// as local.
///
/// Reported is a `#define` in the body of a function that no `#undef` later in the same
/// function removes.
pub(crate) struct MacroDefinedInFunction(RuleInfo);

impl MacroDefinedInFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "macro-defined-in-function",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a macro is defined inside the body of a function and not removed before it ends",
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
        let undefs: Vec<_> = cx.nodes_of(UNDEF_DIRECTIVE).collect();
        let found: Vec<_> = cx
            .nodes_of(DEFINE_DIRECTIVE)
            .filter(|d| d.ancestors().any(|a| a.kind() == COMPOUND_STMT))
            .filter_map(|d| {
                let body = d.ancestors().filter(|a| a.kind() == COMPOUND_STMT).last()?;
                Some((d, d.ancestors().find(|a| a.kind() == FUNCTION_DEF).unwrap_or(body)))
            })
            .collect();
        for (directive, function) in found {
            let Some(name) = directive.child(NAME) else { continue };
            // `#define` and `#undef` in the same function keep the macro local to it.
            let removed = undefs.iter().any(|u| {
                u.text_range().start > directive.text_range().start
                    && u.text_range().end <= function.text_range().end
                    && u.child(NAME).is_some_and(|n| n.text() == name.text())
            });
            if removed {
                continue;
            }
            let text = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(
                directive,
                format!("`{text}` is defined in a function but stays defined to the end of the file"),
            )
            .emit();
        }
    }
}
