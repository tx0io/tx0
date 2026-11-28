use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FUNC_DECL, IDENT, PARAM_DECL, PARAM_LIST, RECEIVER, RESULT};
use tx0_rule::{Context, Rule};

use super::info;

/// `func (u *User) GetName() string`: Go names a getter after what it returns, as
/// `u.Name()`, and keeps the `Set` prefix for setters. The `Get` prefix only lengthens
/// every call.
///
/// Reported are exported methods named `Get` followed by an upper-case letter that take no
/// parameters and return one result. Code generated from protocol buffers, which uses the
/// prefix, is skipped as generated code.
pub(crate) struct GetterNamedGet(RuleInfo);

impl GetterNamedGet {
    pub(crate) fn new() -> Self {
        Self(info(
            "getter-named-get",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a getter method is named with the prefix `Get`",
        ))
    }
}

impl Default for GetterNamedGet {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GetterNamedGet {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(") Get") {
            return;
        }
        for method in cx.nodes_of(FUNC_DECL) {
            if method.child(RECEIVER).is_none() {
                continue;
            }
            let Some(name) = method.child_token(IDENT) else { continue };
            let text = name.text();
            if text.len() < 4 || !text.starts_with(b"Get") || !text[3].is_ascii_uppercase() {
                continue;
            }
            let params = method
                .child(PARAM_LIST)
                .map_or(0, |l| l.children().filter(|c| c.kind() == PARAM_DECL).count());
            let results = method.child(RESULT).map_or(0, |r| {
                let decls = r.children().filter(|c| c.kind() == PARAM_DECL).count();
                if decls == 0 { 1 } else { decls }
            });
            if params != 0 || results != 1 {
                continue;
            }
            let range = name.text_range();
            let shown = String::from_utf8_lossy(&text[3..]).into_owned();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(method),
                format!("a getter is named after what it returns, as `{shown}`"),
            )
            .emit();
        }
    }
}
