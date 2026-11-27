use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, scopes};
use crate::scope::Access;
use crate::syntax::is_superglobal;

/// A variable read in a function that nowhere in the function gets a value: it is not a
/// parameter, not assigned, not bound by `global`, `static`, `use`, `foreach`, `list` or
/// `catch`, and not passed to a call that could assign it by reference. Reading it gives
/// `null` and a warning, and usually means a typo or a variable from another function.
/// Functions whose variables cannot be known from their text, such as those that call
/// `extract` or include files, are left alone.
pub(crate) struct UndefinedVariable(RuleInfo);

impl UndefinedVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "undefined-variable",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a variable is read in a function that never gives it a value",
        ))
    }
}

/// Variables PHP itself sets in a function.
const MAGIC: [&str; 3] = ["http_response_header", "php_errormsg", "argv"];

impl Rule for UndefinedVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = scopes(cx);
        for function in &scopes.functions {
            if function.dynamic {
                continue;
            }
            for (name, uses) in &function.variables {
                if is_superglobal(name) || MAGIC.contains(&name.as_str()) {
                    continue;
                }
                // A variable checked with `isset` or `??` somewhere is expected to be
                // missing at times.
                let defined = uses.iter().any(|u| {
                    matches!(
                        u.access,
                        Access::Write | Access::ReadWrite | Access::Binding | Access::GuardedRead
                    )
                });
                if defined {
                    continue;
                }
                let Some(read) = uses.iter().find(|u| u.access == Access::Read) else { continue };
                let node = cx.tree().node(read.node);
                cx.report(node, format!("`${name}` is never given a value in this function"))
                    .note("reading it gives null and a warning; check the name, or pass the value in")
                    .emit();
            }
        }
    }
}
