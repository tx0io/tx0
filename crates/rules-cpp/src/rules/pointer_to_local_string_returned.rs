use tx0_cpp::kind::{FUNCTION_DECLARATOR, FUNCTION_DEF, POINTER_DECLARATOR, RETURN_STMT};

use crate::cxx::{MemberCall, by_value, enclosing_function, std_type};
use crate::facts::name_of;
use crate::scope::{DeclKind, Scopes};
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// The storage behind `s.c_str()`, `v.data()` or a `std::string_view` of `s` belongs to `s`;
/// when `s` is a local variable it is freed as the function returns, and the caller gets a
/// dangling pointer or view.
pub(crate) struct PointerToLocalStringReturned(RuleInfo);

impl PointerToLocalStringReturned {
    pub(crate) fn new() -> Self {
        Self(info(
            "pointer-to-local-string-returned",
            Tier::Default,
            Level::Error,
            &["bug", "cwe-562"],
            "a function returns `c_str()` or `data()` of a local string or vector, or a view of a local string, which is destroyed when the function returns",
        ))
    }
}

impl Default for PointerToLocalStringReturned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PointerToLocalStringReturned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(RETURN_STMT) {
            let Some(function) = enclosing_function(stmt).filter(|f| f.kind() == FUNCTION_DEF) else {
                continue;
            };
            let Some(value) = stmt.first_child().map(unparen) else { continue };
            let returns_pointer = function
                .children()
                .find(|c| c.kind() == POINTER_DECLARATOR)
                .is_some_and(|p| p.children().any(|c| c.kind() == FUNCTION_DECLARATOR));
            let returns_view = function.children().any(|c| c.kind() == FUNCTION_DECLARATOR)
                && std_type(
                    cx,
                    function.child(tx0_cpp::kind::SPECIFIERS),
                    &["string_view", "wstring_view", "span"],
                )
                .is_some();
            let (object, what) = if returns_pointer {
                match MemberCall::of(value).filter(|c| matches!(c.name, b"c_str" | b"data")) {
                    Some(call) => (call.object, "a pointer into"),
                    None => continue,
                }
            } else if returns_view {
                (value, "a view of")
            } else {
                continue;
            };
            let Some(decl) = scopes.decl_of(object) else { continue };
            let owner = std_type(cx, decl.specifiers, &["string", "wstring", "vector", "array"]).is_some();
            if decl.kind != DeclKind::Local
                || !by_value(&decl)
                || !owner
                || !decl.certain()
                || enclosing_function(decl.node) != Some(function)
            {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(
                value,
                format!(
                    "{what} the local `{name}` is returned, which is destroyed when the function returns"
                ),
            )
            .label(decl.node, "declared here")
            .note("return the string or vector itself, by value")
            .emit();
        }
    }
}
