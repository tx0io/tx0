use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    ASSIGN_EXPR, COMPOUND_STMT, DECLARATION, EQ, EXPR_STMT, IF_STMT, INIT_DECLARATOR, RETURN_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::facts::{Calls, changes, function_of, mentions, name_of, refers_to};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{Call, is_directive, unparen};

/// `p = malloc(n); if (len > max) return -1;`: the function leaves before `p` is freed or
/// stored anywhere, and the only pointer to the block is gone with the local variable.
///
/// The allocation must be stored in a local variable of the function, and the return
/// must come in a later statement of the same block, or as the last statement of the body
/// of an `if` there, with nothing in between that might give the pointer away: the
/// statements in between may use the memory through it, pass it to functions of the C
/// library that do not keep it, such as `memcpy` and `strlen`, and test it for NULL, and
/// nothing else. Neither the return value nor the body of the `if` may mention it.
pub(crate) struct LeakOnEarlyReturn(RuleInfo);

impl LeakOnEarlyReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "leak-on-early-return",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-401"],
            "a function returns without freeing memory it allocated and still holds only in a local variable",
        ))
    }
}

impl Default for LeakOnEarlyReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LeakOnEarlyReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let names: [&[u8]; 4] = [b"malloc", b"calloc", b"strdup", b"strndup"];
        for call in Calls::named(cx, &names) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some((stmt, decl)) = stored(&scopes, call.node) else { continue };
            if !as_written(&scopes, stmt) {
                continue;
            }
            let Some(exit) = leaking_return(&scopes, stmt, decl) else { continue };
            let name = name_of(decl.name);
            cx.report(exit, format!("this returns without freeing `{name}`"))
                .label(call.node, "allocated here")
                .note("the only pointer to the memory is lost when the function returns")
                .emit();
        }
    }
}

/// The statement that stores an allocation in a local variable, and the variable.
fn stored<'a>(scopes: &Scopes<'a>, call: SyntaxNode<'a>) -> Option<(SyntaxNode<'a>, Decl<'a>)> {
    let mut node = call;
    let mut parent = node.parent()?;
    while parent.kind() == tx0_cpp::kind::CAST_EXPR || parent.kind() == tx0_cpp::kind::PAREN_EXPR {
        node = parent;
        parent = node.parent()?;
    }
    let (stmt, decl) = if parent.kind() == ASSIGN_EXPR && parent.child_token(EQ).is_some() {
        let stmt = parent.parent().filter(|s| s.kind() == EXPR_STMT)?;
        (stmt, scopes.decl_of(parent.first_child()?)?)
    } else if parent.kind() == INIT_DECLARATOR {
        let stmt = parent.parent().filter(|s| s.kind() == DECLARATION)?;
        let name = crate::syntax::declarator_name(parent.first_child()?)?;
        let function = function_of(stmt)?;
        let decl = function
            .descendants()
            .filter(|n| n.kind() == tx0_cpp::kind::NAME_REF && n.text() == name.text())
            .find_map(|n| scopes.decl_of(n).filter(|d| d.node == parent))?;
        (stmt, decl)
    } else {
        return None;
    };
    let block = stmt.parent().filter(|b| b.kind() == COMPOUND_STMT)?;
    let function = function_of(block)?;
    let own = decl.kind == DeclKind::Local && decl.certain() && function_of(decl.node) == Some(function);
    (own && !crate::facts::address_taken(scopes, function, decl)).then_some((stmt, decl))
}

/// The first return after the allocation that leaves the function with the memory still
/// held only by the variable.
fn leaking_return<'a>(scopes: &Scopes<'_>, stmt: SyntaxNode<'a>, decl: Decl<'_>) -> Option<SyntaxNode<'a>> {
    let mut next = stmt.next_sibling();
    while let Some(current) = next {
        next = current.next_sibling();
        let kind = current.kind();
        if is_directive(kind) {
            return None;
        }
        if kind == RETURN_STMT {
            return (!mentions(scopes, current, decl)).then_some(current);
        }
        if kind == IF_STMT {
            let parts: Vec<_> = current.children().collect();
            let [condition, body] = parts.as_slice() else { return None };
            if mentions(scopes, *condition, decl) {
                if super::null_tested(scopes, unparen(*condition), true) == Some(decl) {
                    continue;
                }
                return None;
            }
            if mentions(scopes, *body, decl) {
                return None;
            }
            let last = if body.kind() == COMPOUND_STMT { body.children().last() } else { Some(*body) };
            if let Some(exit) = last.filter(|l| l.kind() == RETURN_STMT) {
                let plain = !body.descendants().skip(1).any(|d| {
                    is_directive(d.kind())
                        || [tx0_cpp::kind::GOTO_STMT, tx0_cpp::kind::LABELED_STMT, tx0_cpp::kind::MACRO_STMT]
                            .contains(&d.kind())
                });
                if plain && as_written(scopes, *body) {
                    return Some(exit);
                }
                return None;
            }
            if body.descendants().any(|d| d.kind() == RETURN_STMT || d.kind() == tx0_cpp::kind::GOTO_STMT) {
                return None;
            }
            continue;
        }
        if !(kind == EXPR_STMT || kind == DECLARATION) {
            return None;
        }
        if current.descendants().skip(1).any(|d| crate::syntax::is_statement(d.kind())) {
            return None;
        }
        if mentions(scopes, current, decl) && !kept(scopes, current, decl) {
            return None;
        }
    }
    None
}

/// Whether every mention of the variable in a statement leaves the pointer where it is:
/// a use of the memory through it, or an argument of a library function that does not keep
/// its arguments.
fn kept(scopes: &Scopes<'_>, stmt: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    if changes(scopes, stmt, decl) {
        return false;
    }
    let harmless: [&[u8]; 14] = [
        b"memset",
        b"memcpy",
        b"memmove",
        b"memcmp",
        b"strcpy",
        b"strncpy",
        b"strcat",
        b"strlen",
        b"strcmp",
        b"strncmp",
        b"sprintf",
        b"snprintf",
        b"printf",
        b"fprintf",
    ];
    stmt.descendants().filter(|n| n.kind() == tx0_cpp::kind::NAME_REF).all(|name| {
        if !refers_to(scopes, name, decl) {
            return name.text() != decl.name.text();
        }
        let mut place = name;
        while let Some(parent) = place.parent().filter(|p| p.kind() == tx0_cpp::kind::PAREN_EXPR) {
            place = parent;
        }
        let Some(parent) = place.parent() else { return false };
        let through = (parent.kind() == tx0_cpp::kind::INDEX_EXPR && parent.first_child() == Some(place))
            || (parent.kind() == tx0_cpp::kind::FIELD_EXPR
                && parent.child_token(tx0_cpp::kind::ARROW).is_some())
            || (parent.kind() == tx0_cpp::kind::PREFIX_EXPR
                && parent.child_token(tx0_cpp::kind::STAR).is_some());
        let argument = parent.kind() == tx0_cpp::kind::ARG_LIST
            && parent
                .parent()
                .and_then(Call::of)
                .is_some_and(|c| harmless.contains(&c.name()) && library_function(scopes, c.name()));
        if argument {
            return true;
        }
        if !through || crate::syntax::in_macro_use(parent, |n| super::known_function(scopes, n)) {
            return false;
        }
        // `&p->list` gives the block away as surely as `p` does.
        let mut outer = parent;
        while let Some(up) = outer.parent().filter(|u| {
            [tx0_cpp::kind::PAREN_EXPR, tx0_cpp::kind::FIELD_EXPR, tx0_cpp::kind::INDEX_EXPR]
                .contains(&u.kind())
        }) {
            outer = up;
        }
        !outer.parent().is_some_and(|u| {
            u.kind() == tx0_cpp::kind::PREFIX_EXPR && u.child_token(tx0_cpp::kind::AMP).is_some()
        })
    })
}
