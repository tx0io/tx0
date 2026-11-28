use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{ASSIGN_EXPR, COMPOUND_STMT, DECLARATION, EQ, EXPR_STMT, RETURN_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::facts::{address_taken, dereference, function_of, mentions, name_of, refers_to};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{Call, is_directive, unparen};

/// `free(p);` and then `p->next` or `*p` a few statements later in the same block: the
/// memory is read or written after it was given back, while the allocator may already
/// have handed it out again.
///
/// The statements in between must be expression statements or declarations that do not
/// mention `p` and call only functions of the C library, so that nothing can have given
/// `p` a new value or left the block; `p` must be a local variable or parameter whose
/// address is never taken. The first statement after the call that mentions `p` is the
/// one looked at: if it assigns `p` a new value first, all is well.
pub(crate) struct UseAfterFree(RuleInfo);

impl UseAfterFree {
    pub(crate) fn new() -> Self {
        Self(info(
            "use-after-free",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-416"],
            "memory is used through a pointer after the pointer was freed",
        ))
    }
}

impl Default for UseAfterFree {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UseAfterFree {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"free") {
            return;
        }
        for call in crate::facts::Calls::named(cx, &[b"free"]) {
            let Some(stmt) = call.node.parent().filter(|p| p.kind() == EXPR_STMT) else { continue };
            let Some(block) = stmt.parent().filter(|b| b.kind() == COMPOUND_STMT) else { continue };
            let Some(decl) = freed_variable(&scopes, call) else { continue };
            let function = function_of(block).unwrap_or(block);
            if address_taken(&scopes, function, decl) || !as_written(&scopes, stmt) {
                continue;
            }
            let mut next = stmt.next_sibling();
            while let Some(current) = next {
                next = current.next_sibling();
                if !mentions(&scopes, current, decl) {
                    if super::double_free::harmless(&scopes, current, decl) {
                        continue;
                    }
                    break;
                }
                if let Some(used) = use_in(&scopes, current, decl) {
                    let name = name_of(decl.name);
                    cx.report(used, format!("`{name}` is used after it was freed"))
                        .label(call.node, "freed here")
                        .note("the memory may already belong to another allocation")
                        .emit();
                }
                break;
            }
        }
    }
}

/// The local variable or parameter a call `free(p)` frees.
fn freed_variable<'a>(scopes: &Scopes<'a>, call: Call<'_>) -> Option<Decl<'a>> {
    let args = call.arguments()?;
    let [arg] = args.as_slice() else { return None };
    let decl = scopes.decl_of(*arg)?;
    (matches!(decl.kind, DeclKind::Local | DeclKind::Parameter) && decl.certain()).then_some(decl)
}

/// Where the first statement after the call to `free` that mentions the variable reads
/// memory through it, unless the statement gives it a new value first.
fn use_in<'a>(scopes: &Scopes<'_>, stmt: SyntaxNode<'a>, decl: Decl<'_>) -> Option<SyntaxNode<'a>> {
    let kind = stmt.kind();
    if !(kind == EXPR_STMT || kind == RETURN_STMT || kind == DECLARATION) || is_directive(kind) {
        return None;
    }
    if stmt.descendants().skip(1).any(|d| crate::syntax::is_statement(d.kind())) {
        return None;
    }
    if crate::facts::branches(stmt) {
        return None;
    }
    if let Some(expr) = stmt.first_child().filter(|_| kind == EXPR_STMT) {
        // `p = p->next;` reads before it assigns; `p = NULL;` does not read.
        if expr.kind() == ASSIGN_EXPR && expr.child_token(EQ).is_some() {
            let target = expr.first_child().map(unparen)?;
            if refers_to(scopes, target, decl) {
                let value = expr.children().nth(1)?;
                return dereference(scopes, value, decl);
            }
        }
    }
    dereference(scopes, stmt, decl)
}
