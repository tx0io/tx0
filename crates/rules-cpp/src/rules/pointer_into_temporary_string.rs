use tx0_cpp::kind::{ASSIGN_EXPR, EQ, INIT_DECLARATOR, POINTER_DECLARATOR};

use crate::cxx::{MemberCall, temporary_string};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `const char *p = std::to_string(n).c_str();` takes a pointer into a temporary `std::string`
/// that is destroyed when the statement ends; `p` dangles from the next line on. The string
/// needs a name that lives as long as the pointer is used. Temporaries counted are calls of
/// `std::string`, `std::to_string` and `std::format`, of `.str()` and `.substr()`, and
/// concatenations with `+`.
pub(crate) struct PointerIntoTemporaryString(RuleInfo);

impl PointerIntoTemporaryString {
    pub(crate) fn new() -> Self {
        Self(info(
            "pointer-into-temporary-string",
            Tier::Default,
            Level::Error,
            &["bug", "cwe-416"],
            "a pointer from `c_str()` or `data()` of a temporary string is kept, and the string is destroyed at the end of the statement",
        ))
    }
}

impl Default for PointerIntoTemporaryString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PointerIntoTemporaryString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("c_str") && !cx.text().contains("data()") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut kept = Vec::new();
        for init in cx.nodes_of(INIT_DECLARATOR) {
            let pointer = init.first_child().is_some_and(|d| d.kind() == POINTER_DECLARATOR);
            if pointer && init.child_token(EQ).is_some() {
                kept.extend(init.children().last());
            }
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            if let Some(op) = operation(assign).filter(|o| o.op() == EQ) {
                kept.push(op.right);
            }
        }
        for value in kept {
            let Some(call) = MemberCall::of(unparen(value)) else { continue };
            if !matches!(call.name, b"c_str" | b"data") || !temporary_string(cx, &scopes, call.object) {
                continue;
            }
            let method = String::from_utf8_lossy(call.name);
            cx.report(call.call, format!("`{method}()` points into a temporary string that is destroyed at the end of the statement"))
                .note("keep the string in a named variable for as long as the pointer is used")
                .emit();
        }
    }
}
