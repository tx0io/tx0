use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, FUNC_DECL, IDENT, NAME, PARAM_DECL, RECEIVER};
use tx0_rule::{Context, Rule};

use super::info;

/// `func (s *Server) Version() string { return version }`: the method never uses its
/// receiver, so the name only suggests that it does. Leaving the receiver unnamed, or
/// naming it `_`, says that the method does not depend on the value.
///
/// Reported are named receivers of methods with a body that never mention the name.
pub(crate) struct UnusedReceiver(RuleInfo);

impl UnusedReceiver {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-receiver",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a method names its receiver but never uses it",
        ))
    }
}

impl Default for UnusedReceiver {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedReceiver {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(FUNC_DECL) {
            let Some(decl) =
                method.child(RECEIVER).and_then(|r| r.children().find(|c| c.kind() == PARAM_DECL))
            else {
                continue;
            };
            let Some(name) = decl.child_token(IDENT) else { continue };
            if name.text() == b"_" {
                continue;
            }
            let Some(body) = method.child(BLOCK) else { continue };
            if body.descendants().any(|n| n.kind() == NAME && n.text() == name.text()) {
                continue;
            }
            let range = name.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(method),
                format!("the receiver `{}` is never used", String::from_utf8_lossy(name.text())),
            )
            .note("leave it unnamed, or name it `_`")
            .emit();
        }
    }
}
