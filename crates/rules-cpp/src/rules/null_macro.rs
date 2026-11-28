use tx0_cpp::kind::NAME_REF;
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `NULL` is an integer constant in C++, so it takes part in overload resolution as a number
/// and converts to integers. `nullptr` converts only to pointers. The fix replaces it.
pub(crate) struct NullMacro(RuleInfo);

impl NullMacro {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-macro",
            Tier::Strict,
            Level::Note,
            &["style"],
            "the macro `NULL` is used as a null pointer, where `nullptr` has a pointer type",
        ))
    }
}

impl Default for NullMacro {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullMacro {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("NULL") {
            return;
        }
        let scopes = Scopes::of(cx);
        if scopes.mentions(b"NULL") {
            return;
        }
        for name in cx.nodes_of(NAME_REF) {
            if name.text() != b"NULL" || !super::as_written(&scopes, name) {
                continue;
            }
            let range = name.text_range();
            cx.report(name, "`NULL` is used where `nullptr` says pointer")
                .fix(
                    Applicability::Safe,
                    "write `nullptr`",
                    vec![Edit { span: Span::new(range.start, range.end), replacement: "nullptr".to_owned() }],
                )
                .emit();
        }
    }
}
