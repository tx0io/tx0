use tx0_cpp::kind::{FUNCTION_DECLARATOR, FUNCTION_DEF, REFERENCE_DECLARATOR, RETURN_STMT};

use crate::cxx::{by_value, enclosing_function};
use crate::facts::name_of;
use crate::scope::{DeclKind, Scopes};
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `const std::string &name() { std::string s = ...; return s; }` returns a reference to an
/// object that dies at the end of the function; the caller reads freed stack memory. The
/// function returns by value instead, or returns an object that outlives the call.
pub(crate) struct ReferenceToLocalReturned(RuleInfo);

impl ReferenceToLocalReturned {
    pub(crate) fn new() -> Self {
        Self(info(
            "reference-to-local-returned",
            Tier::Recommended,
            Level::Error,
            &["bug", "cwe-562"],
            "a function that returns a reference returns a local variable or by-value parameter, which is destroyed when the function returns",
        ))
    }
}

impl Default for ReferenceToLocalReturned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReferenceToLocalReturned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('&') {
            return;
        }
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(RETURN_STMT) {
            let Some(function) = enclosing_function(stmt).filter(|f| f.kind() == FUNCTION_DEF) else {
                continue;
            };
            let returns_reference = function
                .children()
                .find(|c| c.kind() == REFERENCE_DECLARATOR)
                .is_some_and(|r| r.children().any(|c| c.kind() == FUNCTION_DECLARATOR));
            if !returns_reference {
                continue;
            }
            let Some(value) = stmt.first_child().map(unparen) else { continue };
            let Some(decl) = scopes.decl_of(value) else { continue };
            let local = matches!(decl.kind, DeclKind::Local | DeclKind::Parameter);
            if !local
                || !by_value(&decl)
                || !decl.certain()
                || enclosing_function(decl.node) != Some(function)
            {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(
                value,
                format!("a reference to `{name}` is returned, which is destroyed when the function returns"),
            )
            .label(decl.node, "declared here")
            .note("return by value, or return an object that outlives the call")
            .emit();
        }
    }
}
