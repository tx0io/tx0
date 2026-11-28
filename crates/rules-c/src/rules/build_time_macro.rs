use tx0_c::kind::NAME_REF;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `printf("built %s", __DATE__)`: the macros differ on every build, so the same source
/// never builds to the same binary, which breaks reproducible builds and caches.
pub(crate) struct BuildTimeMacro(RuleInfo);

impl BuildTimeMacro {
    pub(crate) fn new() -> Self {
        Self(info(
            "build-time-macro",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "the date or time of compilation is used through `__DATE__`, `__TIME__` or `__TIMESTAMP__`",
        ))
    }
}

impl Default for BuildTimeMacro {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BuildTimeMacro {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !(text.contains("__DATE__") || text.contains("__TIME__") || text.contains("__TIMESTAMP__")) {
            return;
        }
        let found: Vec<_> = cx
            .nodes_of(NAME_REF)
            .filter(|n| matches!(n.text(), b"__DATE__" | b"__TIME__" | b"__TIMESTAMP__"))
            .collect();
        for name in found {
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(name, format!("`{shown}` makes every build different")).emit();
        }
    }
}
