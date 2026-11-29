use crate::facts::Calls;
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::exit` runs the destructors of static objects but not of the objects on the stack, so
/// files are not flushed and locks not released by their owners; `quick_exit` and `_Exit` skip
/// even more. Returning from `main`, or throwing an exception that `main` handles, unwinds
/// properly.
pub(crate) struct ExitSkipsDestructors(RuleInfo);

impl ExitSkipsDestructors {
    pub(crate) fn new() -> Self {
        Self(info(
            "exit-skips-destructors",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "the program ends with `exit` or `quick_exit`, which skip the destructors of local objects",
        ))
    }
}

impl Default for ExitSkipsDestructors {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExitSkipsDestructors {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = Calls::named(cx, &[b"exit", b"quick_exit", b"_Exit"]);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            if !super::library_function(&scopes, call.name()) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name());
            cx.report(call.node, format!("`{name}` ends the program without destroying local objects"))
                .note("return from `main`, or throw an exception that `main` handles")
                .emit();
        }
    }
}
