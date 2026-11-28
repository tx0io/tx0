use crate::facts::Calls;
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// The C allocation functions hand out raw bytes: no constructor runs, no destructor runs on
/// `free`, and objects of most class types cannot live there. `new` with smart pointers or
/// containers manage objects.
pub(crate) struct CMemoryManagement(RuleInfo);

impl CMemoryManagement {
    pub(crate) fn new() -> Self {
        Self(info(
            "c-memory-management",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "memory is managed with `malloc`, `calloc`, `realloc` or `free`, which do not run constructors or destructors",
        ))
    }
}

impl Default for CMemoryManagement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CMemoryManagement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = Calls::named(cx, &[b"malloc", b"calloc", b"realloc", b"free"]);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            if !super::library_function(&scopes, call.name()) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name());
            cx.report(call.node, format!("memory is managed with `{name}`"))
                .note("use containers, `std::make_unique` or `new` and `delete` through an owner")
                .emit();
        }
    }
}
