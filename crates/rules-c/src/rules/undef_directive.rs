use tx0_c::kind::{NAME, UNDEF_DIRECTIVE};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `#undef BUFSIZE`: removing a macro makes the meaning of a name depend on where in the
/// file it is read, and code that moves past the `#undef` changes meaning silently.
pub(crate) struct UndefDirective(RuleInfo);

impl UndefDirective {
    pub(crate) fn new() -> Self {
        Self(info(
            "undef-directive",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a macro definition is removed with `#undef`",
        ))
    }
}

impl Default for UndefDirective {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UndefDirective {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for directive in cx.nodes_of(UNDEF_DIRECTIVE) {
            let Some(name) = directive.child(NAME) else { continue };
            let text = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(
                directive,
                format!("`#undef {text}` makes the meaning of `{text}` depend on the place"),
            )
            .emit();
        }
    }
}
