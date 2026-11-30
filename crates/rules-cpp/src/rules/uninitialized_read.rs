use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    COMMA, COMPOUND_STMT, DECLARATION, EQ, EXPR_STMT, INIT_DECLARATOR, LABEL, NAME, NAME_REF, RETURN_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::facts::{address_taken, branches, function_of, mentions, name_of, refers_to};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{is_directive, operation};
use crate::types::{Base, decl_type};

/// `int n; total += n;`: a local variable without an initializer holds an indeterminate
/// value until something is assigned to it, and reading it before is undefined.
///
/// The variable must be a scalar declared without initializer in a block, never have its
/// address taken, and the function must have no labels. The statements after the
/// declaration in the same block are followed while they do not mention the variable and
/// call no macro that could assign it; the first statement that mentions it is reported
/// if it is a plain expression statement, return or declaration that reads it before
/// assigning it.
pub(crate) struct UninitializedRead(RuleInfo);

impl UninitializedRead {
    pub(crate) fn new() -> Self {
        Self(info(
            "uninitialized-read",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-457"],
            "a local variable is read before any value is assigned to it",
        ))
    }
}

impl Default for UninitializedRead {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UninitializedRead {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for init in cx.nodes_of(INIT_DECLARATOR) {
            // A variable bound to a register with `asm("sp")` is read for that register.
            let bound = init.children().any(|c| c.kind() == tx0_cpp::kind::ASM_LABEL);
            // `int n{0};` and `int n(0);` initialize as `int n = 0;` does.
            let constructed = init
                .children()
                .any(|c| matches!(c.kind(), tx0_cpp::kind::INITIALIZER_LIST | tx0_cpp::kind::ARG_LIST));
            if bound
                || constructed
                || init.child_token(EQ).is_some()
                || init.first_child().is_none_or(|d| d.kind() != NAME)
            {
                continue;
            }
            let Some(declaration) = init.parent().filter(|d| d.kind() == DECLARATION) else { continue };
            if declaration.parent().is_none_or(|b| b.kind() != COMPOUND_STMT) {
                continue;
            }
            let Some(function) = function_of(declaration) else { continue };
            let Some(decl) = declared(&scopes, declaration, init) else { continue };
            if decl.kind != DeclKind::Local || !decl.certain() {
                continue;
            }
            let scalar = decl_type(&scopes, &decl).is_some_and(|t| {
                t.derived.is_empty() && !matches!(t.base, Base::Record(_)) && !t.is_volatile()
            });
            if !scalar {
                continue;
            }
            let Some(read) = first_read(&scopes, declaration, decl) else { continue };
            if !as_written(&scopes, read)
                || address_taken(&scopes, function, decl)
                || bound_by_reference(&scopes, function, decl)
                || function.descendants().any(|n| n.kind() == LABEL)
            {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(read, format!("`{name}` is read before a value is assigned to it"))
                .label(init, "declared here without a value")
                .emit();
        }
    }
}

/// Whether the variable may be bound to a reference that assigns it: it is an argument of
/// a call by itself, an operand of `>>` as `std::cin >> n` is, or a lambda names it.
fn bound_by_reference(scopes: &Scopes<'_>, function: SyntaxNode<'_>, decl: crate::scope::Decl<'_>) -> bool {
    function.descendants().any(|n| match n.kind() {
        k if k == tx0_cpp::kind::ARG_LIST => {
            n.children().enumerate().any(|(i, a)| refers_to(scopes, a, decl) && !by_value(scopes, n, i))
        }
        k if k == tx0_cpp::kind::BINARY_EXPR => crate::syntax::operation(n)
            .is_some_and(|o| o.op() == crate::syntax::GT2 && refers_to(scopes, o.right, decl)),
        k if k == tx0_cpp::kind::LAMBDA_EXPR => {
            mentions(scopes, n, decl)
                || n.child(tx0_cpp::kind::LAMBDA_CAPTURE)
                    .is_some_and(|c| c.child_token(tx0_cpp::kind::AMP).is_some())
        }
        _ => false,
    })
}

/// Whether the argument at a position of a call goes to a parameter that the file declares
/// by value, so that passing the variable reads it.
fn by_value(scopes: &Scopes<'_>, args: SyntaxNode<'_>, position: usize) -> bool {
    let callee = args
        .parent()
        .filter(|c| c.kind() == tx0_cpp::kind::CALL_EXPR)
        .and_then(tx0_syntax::SyntaxNode::first_child);
    let Some(function) = callee.and_then(|c| scopes.decl_of(c)) else { return false };
    let Some(declarator) = function.declarator.filter(|d| d.kind() == tx0_cpp::kind::FUNCTION_DECLARATOR)
    else {
        return false;
    };
    let params = crate::cxx::params(declarator);
    let Some(param) = params.get(position) else { return false };
    param.children().all(|c| c.kind() != tx0_cpp::kind::REFERENCE_DECLARATOR)
        && param.child(tx0_cpp::kind::SPECIFIERS).is_some_and(|s| {
            s.child_tokens().any(|t| {
                tx0_cpp::kind::TYPE_KEYWORDS.contains(t.kind()) && t.kind() != tx0_cpp::kind::AUTO_KW
            })
        })
}

/// The declaration of a declarator, found through a reference to it after the declaration.
fn declared<'a>(scopes: &Scopes<'a>, declaration: SyntaxNode<'_>, init: SyntaxNode<'_>) -> Option<Decl<'a>> {
    let name = crate::syntax::declarator_name(init.first_child()?)?;
    let mut next = declaration.next_sibling();
    while let Some(stmt) = next {
        if let Some(found) = stmt
            .descendants()
            .filter(|n| n.kind() == NAME_REF && n.text() == name.text())
            .find_map(|n| scopes.decl_of(n).filter(|d| d.node == init))
        {
            return Some(found);
        }
        next = stmt.next_sibling();
    }
    None
}

/// The first read of the variable in the statements after its declaration, if it comes
/// before any assignment as far as straight-line code shows.
fn first_read<'a>(
    scopes: &Scopes<'_>,
    declaration: SyntaxNode<'a>,
    decl: Decl<'_>,
) -> Option<SyntaxNode<'a>> {
    let mut next = declaration.next_sibling();
    while let Some(stmt) = next {
        next = stmt.next_sibling();
        // A directive inside a statement, as an `#include` of the cases of a `switch`,
        // brings in code that may assign the variable.
        if is_directive(stmt.kind())
            || stmt.kind() == tx0_cpp::kind::MACRO_STMT
            || stmt.descendants().any(|n| is_directive(n.kind()))
        {
            return None;
        }
        if !mentions(scopes, stmt, decl) {
            if stmt.descendants().any(|n| maybe_macro(scopes, n)) {
                return None;
            }
            continue;
        }
        let kind = stmt.kind();
        if !(kind == EXPR_STMT || kind == RETURN_STMT || kind == DECLARATION)
            || stmt.descendants().skip(1).any(|d| crate::syntax::is_statement(d.kind()))
            || branches(stmt)
            || stmt.descendants().any(|n| operation(n).is_some_and(|o| o.op() == COMMA))
        {
            return None;
        }
        let mut refs = stmt.descendants().filter(|n| refers_to(scopes, *n, decl));
        let read = refs.find(|n| {
            // A name that is called is a macro of the same name, as in `n = n(x)`.
            let called = n
                .parent()
                .is_some_and(|p| p.kind() == tx0_cpp::kind::CALL_EXPR && p.first_child() == Some(*n));
            !called
                && !assigned(*n)
                && !n.ancestors().take_while(|a| *a != stmt).any(|a| a.kind() == tx0_cpp::kind::SIZEOF_EXPR)
        })?;
        // A read inside the arguments of a macro may be no read at all.
        return super::as_written(scopes, read).then_some(read);
    }
    None
}

/// Whether a name is the target of a plain assignment.
fn assigned(name: SyntaxNode<'_>) -> bool {
    let mut place = name;
    while let Some(parent) = place.parent().filter(|p| p.kind() == tx0_cpp::kind::PAREN_EXPR) {
        place = parent;
    }
    place.parent().is_some_and(|p| {
        p.kind() == tx0_cpp::kind::ASSIGN_EXPR
            && p.child_token(EQ).is_some()
            && p.first_child() == Some(place)
    })
}

/// Whether a node may be a macro that could assign a variable by its name: a call or name
/// the file defines as a macro, or spelled in capitals as macros are.
fn maybe_macro(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> bool {
    if node.kind() != NAME_REF {
        return false;
    }
    let text = node.text();
    scopes.is_macro(text)
        || (text.iter().any(u8::is_ascii_uppercase) && !text.iter().any(u8::is_ascii_lowercase))
}
