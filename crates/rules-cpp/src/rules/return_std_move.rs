use tx0_cpp::kind::RETURN_STMT;
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::{NamedCall, is_reference, std_name};
use crate::facts::name_of;
use crate::scope::{DeclKind, Scopes};
use crate::syntax::same_tokens;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `return std::move(result);` turns the returned object into an rvalue reference, so the
/// compiler cannot construct `result` in the caller's storage and has to move it. A plain
/// `return result;` already moves when it does not elide the copy.
pub(crate) struct ReturnStdMove(RuleInfo);

impl ReturnStdMove {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-std-move",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a local variable or by-value parameter is returned through `std::move`, which prevents copy elision",
        ))
    }
}

impl Default for ReturnStdMove {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnStdMove {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("move") {
            return;
        }
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(RETURN_STMT) {
            let Some(value) = stmt.first_child().map(unparen) else { continue };
            let Some(call) = NamedCall::of(value) else { continue };
            if std_name(cx, call.callee, &["move"]).is_none() {
                continue;
            }
            let Some(arguments) = call.arguments() else { continue };
            let [moved] = arguments.as_slice() else { continue };
            let Some(decl) = scopes.decl_of(*moved) else { continue };
            let by_value = matches!(decl.kind, DeclKind::Local | DeclKind::Parameter)
                && !is_reference(&decl)
                && decl.declarator.is_some_and(|d| d.kind() == tx0_cpp::kind::NAME);
            if !by_value || !decl.certain() || !same_function_and_type(stmt, &decl) {
                continue;
            }
            let name = name_of(decl.name);
            let range = value.text_range();
            let message = if decl.kind == DeclKind::Parameter {
                format!("`std::move` on the returned parameter `{name}` is redundant")
            } else {
                format!("`std::move` on the returned `{name}` prevents copy elision")
            };
            cx.report(value, message)
                .note(format!("write `return {name};`, which moves when it cannot elide"))
                .fix(
                    Applicability::Unsafe,
                    "return the variable itself",
                    vec![Edit { span: Span::new(range.start, range.end), replacement: name }],
                )
                .emit();
        }
    }
}

/// Whether the variable belongs to the function the `return` is in, not to a function
/// around a lambda, and is declared with the same specifiers as the function's result, so
/// that the plain `return` would elide or move. When the types differ, `std::move` may be
/// needed to convert by moving.
fn same_function_and_type(stmt: tx0_syntax::SyntaxNode<'_>, decl: &crate::scope::Decl<'_>) -> bool {
    let Some(function) = crate::cxx::enclosing_function(stmt) else { return false };
    if function.kind() != tx0_cpp::kind::FUNCTION_DEF
        || crate::cxx::enclosing_function(decl.node) != Some(function)
    {
        return false;
    }
    let returns_value = function.children().any(|c| c.kind() == tx0_cpp::kind::FUNCTION_DECLARATOR);
    let (Some(result), Some(declared)) = (function.child(tx0_cpp::kind::SPECIFIERS), decl.specifiers) else {
        return false;
    };
    let plain = |s: tx0_syntax::SyntaxNode<'_>| {
        s.child_tokens().all(|t| !matches!(t.kind(), k if k == tx0_cpp::kind::AUTO_KW))
            && s.children().all(|c| c.kind() == tx0_cpp::kind::TYPEDEF_NAME)
    };
    returns_value
        && plain(result)
        && plain(declared)
        && same_tokens(
            result.children().next().unwrap_or(result),
            declared.children().next().unwrap_or(declared),
        )
        && result.child_tokens().count() == 0
        && declared.child_tokens().count() == 0
}
