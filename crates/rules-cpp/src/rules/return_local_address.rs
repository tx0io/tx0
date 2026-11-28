use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{AMP, ARROW, FIELD_EXPR, FUNCTION_DEF, INDEX_EXPR, NAME_REF, PREFIX_EXPR, RETURN_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::unparen;
use crate::types::{Derived, derivations};

/// `return &x;` or `return buf;` for a local variable `x` or a local array `buf`: the
/// variable ends with the function, so the caller gets a pointer to memory that is reused
/// by the next call.
///
/// The variable must be declared in the function without `static`, `extern` or
/// `thread_local`, in every branch of the conditional directives around it, and an array
/// must have its brackets in its own declarator. The address of a field or an element of
/// such a variable counts too, but not an element reached through a pointer.
pub(crate) struct ReturnLocalAddress(RuleInfo);

impl ReturnLocalAddress {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-local-address",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a function returns the address of one of its local variables",
        ))
    }
}

impl Default for ReturnLocalAddress {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnLocalAddress {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(RETURN_STMT) {
            let Some(value) = stmt.first_child().map(unparen) else { continue };
            let local = if value.kind() == PREFIX_EXPR && value.child_token(AMP).is_some() {
                value.first_child().and_then(|object| storage_of(&scopes, object))
            } else {
                scopes.decl_of(value).filter(|d| is_array(d))
            };
            let Some(decl) = local.filter(|d| local_here(d, stmt)) else { continue };
            let reference = decl.declarator.is_some_and(|d| d.kind() == tx0_cpp::kind::REFERENCE_DECLARATOR);
            if reference || !returns_pointer(stmt) || !as_written(&scopes, stmt) {
                continue;
            }
            let name = String::from_utf8_lossy(decl.name.text()).into_owned();
            cx.report(value, format!("the address of the local variable `{name}` is returned"))
                .label(decl.node, "declared here, and gone when the function returns")
                .note("the caller gets a pointer to memory the next call reuses")
                .emit();
        }
    }
}

/// Whether the function a `return` is in returns a pointer, so that an array returned
/// decays to one rather than initializing an object such as a `std::string`.
fn returns_pointer(stmt: tx0_syntax::SyntaxNode<'_>) -> bool {
    let Some(function) = crate::cxx::enclosing_function(stmt) else { return false };
    if function.kind() != tx0_cpp::kind::FUNCTION_DEF {
        return false;
    }
    let Some(declarator) = function.children().find(|c| crate::syntax::DECLARATORS.contains(&c.kind()))
    else {
        return false;
    };
    declarator.kind() == tx0_cpp::kind::POINTER_DECLARATOR
        && declarator.children().any(|c| c.kind() == tx0_cpp::kind::FUNCTION_DECLARATOR)
}

/// The local variable whose storage an object is part of: the variable itself, one of its
/// fields, or an element of a local array.
fn storage_of<'a>(scopes: &Scopes<'a>, object: SyntaxNode<'a>) -> Option<Decl<'a>> {
    let object = unparen(object);
    let kind = object.kind();
    if kind == NAME_REF {
        return scopes.decl_of(object);
    }
    if kind == FIELD_EXPR && object.child_token(ARROW).is_none() {
        return storage_of(scopes, object.first_child()?);
    }
    if kind == INDEX_EXPR {
        let base = unparen(object.first_child()?);
        return scopes.decl_of(base).filter(is_array);
    }
    None
}

fn is_array(decl: &Decl<'_>) -> bool {
    decl.declarator.and_then(derivations).is_some_and(|d| d.first() == Some(&Derived::Array))
}

/// Whether a variable is a local variable of the function the statement is in.
fn local_here(decl: &Decl<'_>, stmt: SyntaxNode<'_>) -> bool {
    let function =
        |n: SyntaxNode<'_>| n.ancestors().find(|a| a.kind() == FUNCTION_DEF).map(tx0_syntax::SyntaxNode::id);
    decl.kind == DeclKind::Local && decl.certain() && function(decl.node) == function(stmt)
}
