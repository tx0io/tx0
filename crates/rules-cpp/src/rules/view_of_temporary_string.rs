use tx0_cpp::kind::{ARG_LIST, DECLARATION, EQ, INIT_DECLARATOR, INITIALIZER_LIST, NAME};

use crate::cxx::{std_type, temporary_string};
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::string_view v = std::to_string(n);` keeps a view of a temporary `std::string` that is
/// destroyed when the declaration ends, so every later use of `v` reads freed memory. The
/// string needs a variable of its own.
pub(crate) struct ViewOfTemporaryString(RuleInfo);

impl ViewOfTemporaryString {
    pub(crate) fn new() -> Self {
        Self(info(
            "view-of-temporary-string",
            Tier::Default,
            Level::Error,
            &["bug", "cwe-416"],
            "a `std::string_view` is initialized from a temporary string, which is destroyed at the end of the statement",
        ))
    }
}

impl Default for ViewOfTemporaryString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ViewOfTemporaryString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("string_view") {
            return;
        }
        let scopes = Scopes::of(cx);
        for declaration in cx.nodes_of(DECLARATION) {
            if std_type(cx, declaration.child(tx0_cpp::kind::SPECIFIERS), &["string_view", "wstring_view"])
                .is_none()
            {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                if init.first_child().is_none_or(|d| d.kind() != NAME) {
                    continue;
                }
                let value = if init.child_token(EQ).is_some() {
                    init.children().last()
                } else {
                    init.children()
                        .find(|c| c.kind() == ARG_LIST || c.kind() == INITIALIZER_LIST)
                        .and_then(|l| l.children().next())
                };
                let Some(value) = value.filter(|v| temporary_string(cx, &scopes, *v)) else { continue };
                cx.report(
                    value,
                    "the view refers to a temporary string that is destroyed at the end of the declaration",
                )
                .note("keep the string in a `std::string` variable, or make this variable a `std::string`")
                .emit();
            }
        }
    }
}
