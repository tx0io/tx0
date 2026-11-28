use crate::facts::Calls;
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `rand()` has an implementation-defined algorithm, often a weak linear congruential
/// generator with as few as 15 bits, and one hidden global state. The engines and
/// distributions of `<random>` are specified and can be seeded per use; for secrets, an
/// operating system source is needed.
pub(crate) struct CRandomGenerator(RuleInfo);

impl CRandomGenerator {
    pub(crate) fn new() -> Self {
        Self(info(
            "c-random-generator",
            Tier::Strict,
            Level::Note,
            &["security", "cwe-338"],
            "random numbers come from `rand`, whose quality and range are poor and whose state is shared",
        ))
    }
}

impl Default for CRandomGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CRandomGenerator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = Calls::named(cx, &[b"rand", b"srand"]);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            if !super::library_function(&scopes, call.name()) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name());
            cx.report(call.node, format!("`{name}` uses the C library's random generator"))
                .note("use an engine and a distribution from `<random>`")
                .emit();
        }
    }
}
