use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FUNC_DECL, IDENT, PARAM_DECL, RECEIVER, TYPE_NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `func (s *Server) Start()` next to `func (srv *Server) Stop()`: the receiver is the same
/// value in every method, and one short name for it, used throughout, lets readers move
/// between methods without translating. Names such as `this` and `self` carry habits of
/// other languages, where the receiver is implicit.
///
/// Within one file, a method is reported when its receiver name differs from the one the
/// first method of the same type uses, or when the name is `this` or `self`. Blank and
/// missing receiver names are left alone.
pub(crate) struct ReceiverNameMismatch(RuleInfo);

impl ReceiverNameMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "receiver-name-mismatch",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "methods of one type name their receiver differently, or call it `this` or `self`",
        ))
    }
}

impl Default for ReceiverNameMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReceiverNameMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNC_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut first: Vec<(String, String)> = Vec::new();
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(receiver) = function.child(RECEIVER) else { continue };
            let Some(decl) = receiver.descendants().find(|n| n.kind() == PARAM_DECL) else { continue };
            let Some(name) = decl.child_token(IDENT) else { continue };
            let Some(ty) =
                decl.descendants().find(|n| n.kind() == TYPE_NAME).and_then(|t| t.child_token(IDENT))
            else {
                continue;
            };
            let (name_text, ty_text) = (
                String::from_utf8_lossy(name.text()).into_owned(),
                String::from_utf8_lossy(ty.text()).into_owned(),
            );
            if name_text == "_" {
                continue;
            }
            let range = name.text_range();
            let span = tx0_diagnostics::Span::new(range.start, range.end);
            if name_text == "this" || name_text == "self" {
                cx.report_span(span, crate::symbol(function), format!("the receiver is named `{name_text}`"))
                    .note("Go names the receiver with a short form of its type, such as one or two letters")
                    .emit();
                continue;
            }
            match first.iter().find(|(t, _)| *t == ty_text) {
                Some((_, used)) if *used != name_text => {
                    let message = format!(
                        "the receiver is named `{name_text}` here but `{used}` in other methods of `{ty_text}`"
                    );
                    cx.report_span(span, crate::symbol(function), message).emit();
                }
                Some(_) => {}
                None => first.push((ty_text, name_text)),
            }
        }
    }
}
