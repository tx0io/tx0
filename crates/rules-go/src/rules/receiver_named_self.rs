use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{IDENT, PARAM_DECL, RECEIVER};
use tx0_rule::{Context, Rule};

use super::info;

/// `func (this *Server) Start()`: Go has no keyword for the receiver, and names it after
/// its type by convention, as `s` for a `Server`. `this` and `self` carry the habits of
/// other languages and say nothing about the value.
///
/// Reported are receivers named `this` or `self`.
pub(crate) struct ReceiverNamedSelf(RuleInfo);

impl ReceiverNamedSelf {
    pub(crate) fn new() -> Self {
        Self(info(
            "receiver-named-self",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a method receiver is named `this` or `self` instead of after its type",
        ))
    }
}

impl Default for ReceiverNamedSelf {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReceiverNamedSelf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("(this ") && !cx.text().contains("(self ") {
            return;
        }
        for receiver in cx.nodes_of(RECEIVER) {
            let Some(decl) = receiver.children().find(|c| c.kind() == PARAM_DECL) else { continue };
            let Some(name) = decl.child_token(IDENT) else { continue };
            if matches!(name.text(), b"this" | b"self") {
                cx.report(decl, format!("the receiver is named `{}`", String::from_utf8_lossy(name.text())))
                    .note("name it after its type, with a letter or two")
                    .emit();
            }
        }
    }
}
