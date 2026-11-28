use tx0_cpp::kind::{AUTO_KW, DECLARATION, EQ, INIT_DECLARATOR, INITIALIZER_LIST};

use crate::cxx::has_keyword;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `auto x = {1};` deduces `std::initializer_list<int>`, not `int`; the list refers to a
/// temporary array that dies at the end of the full expression in some uses. `auto x = 1;` or
/// `auto x{1};` deduce the element type.
pub(crate) struct AutoFromBraceList(RuleInfo);

impl AutoFromBraceList {
    pub(crate) fn new() -> Self {
        Self(info(
            "auto-from-brace-list",
            Tier::Strict,
            Level::Note,
            &["bug"],
            "a variable declared `auto` is initialized with `= {...}`, which makes it a `std::initializer_list`",
        ))
    }
}

impl Default for AutoFromBraceList {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AutoFromBraceList {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("auto") {
            return;
        }
        for declaration in cx.nodes_of(DECLARATION) {
            if !has_keyword(declaration.child(tx0_cpp::kind::SPECIFIERS), AUTO_KW) {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                if init.child_token(EQ).is_none()
                    || init.children().last().is_none_or(|v| v.kind() != INITIALIZER_LIST)
                {
                    continue;
                }
                cx.report(init, "`auto` with `= {...}` declares a `std::initializer_list`")
                    .note("write `auto x = value;`, or name the list type if a list is meant")
                    .emit();
            }
        }
    }
}
