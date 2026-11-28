use tx0_c::kind::{
    ARROW, ASSIGN_EXPR, BINARY_EXPR, CONST_KW, FIELD_EXPR, FUNCTION_DEF, INDEX_EXPR, NAME_REF, PARAM,
    POSTFIX_EXPR, PREFIX_EXPR, SPECIFIERS, STAR, VOID_KW,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::{DeclKind, Scopes};
use crate::types::{Derived, decl_type, type_of};

/// `size_t count(struct list *l) { ... l->n ... }`: the function only reads what the
/// pointer points to, and declaring it `const struct list *l` says so to callers, lets them
/// pass pointers to constant data, and has the compiler check it.
///
/// Every use of the parameter must read a value of a known scalar type through it, with
/// `*p`, `p->field` or `p[i]`, or compare the pointer; a parameter passed on, returned,
/// stored or changed is left alone, and so are functions whose address is taken, whose
/// type is fixed by whoever calls them.
pub(crate) struct PointerParameterCouldBeConst(RuleInfo);

impl PointerParameterCouldBeConst {
    pub(crate) fn new() -> Self {
        Self(info(
            "pointer-parameter-could-be-const",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a pointer parameter is only read through, so it could point to `const`",
        ))
    }
}

impl Default for PointerParameterCouldBeConst {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PointerParameterCouldBeConst {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let defs: Vec<_> = cx.nodes_of(FUNCTION_DEF).collect();
        if defs.is_empty() {
            return;
        }
        // Names used other than as the callee of a call: functions may be stored as callbacks.
        let mut escaping: Vec<&[u8]> = cx
            .nodes_of(NAME_REF)
            .filter(|n| {
                n.parent().is_none_or(|p| p.kind() != tx0_c::kind::CALL_EXPR || p.first_child() != Some(*n))
            })
            .map(tx0_syntax::SyntaxNode::text)
            .collect();
        escaping.sort_unstable();
        escaping.dedup();
        // The uses of every parameter, by the token of its declared name, found in one pass.
        let mut uses_of: Vec<(tx0_syntax::TokenId, tx0_syntax::SyntaxNode<'_>)> = cx
            .nodes_of(NAME_REF)
            .filter_map(|n| match scopes.resolve(n) {
                crate::scope::Target::Decl(d) if d.kind == DeclKind::Parameter => Some((d.name.id(), n)),
                _ => None,
            })
            .collect();
        uses_of.sort_by_key(|(id, n)| (*id, n.id()));
        for def in defs {
            let Some((function, _)) = super::defined_name(def) else { continue };
            // A function whose name is used other than in a call may be stored as a callback.
            let referenced = escaping.binary_search(&function.as_bytes()).is_ok();
            if referenced || crate::syntax::has_directive(def) {
                continue;
            }
            let Some(declarator) = def.children().find(|c| crate::syntax::DECLARATORS.contains(&c.kind()))
            else {
                continue;
            };
            let Some(params) = crate::types::definition_params(declarator) else { continue };
            for param in params.children().filter(|c| c.kind() == PARAM) {
                let Some(name) = param
                    .children()
                    .find(|c| crate::syntax::DECLARATORS.contains(&c.kind()))
                    .and_then(crate::syntax::declarator_name)
                else {
                    continue;
                };
                let Some(decl) = scopes.declared(name).filter(|d| d.kind == DeclKind::Parameter) else {
                    continue;
                };
                let Some(ty) = decl_type(&scopes, &decl) else { continue };
                // One level of pointer to a non-const, non-void object.
                if ty.derived != [Derived::Pointer { volatile: false }]
                    || matches!(ty.base, crate::types::Base::Void)
                {
                    continue;
                }
                let specifiers = param.child(SPECIFIERS);
                if specifiers
                    .is_some_and(|s| s.child_token(CONST_KW).is_some() || s.child_token(VOID_KW).is_some())
                {
                    continue;
                }
                let start = uses_of.partition_point(|(id, _)| *id < decl.name.id());
                let uses: Vec<_> = uses_of[start..]
                    .iter()
                    .take_while(|(id, _)| *id == decl.name.id())
                    .map(|(_, n)| *n)
                    .collect();
                if uses.is_empty()
                    || !uses.iter().all(|u| read_only(&scopes, *u))
                    || !as_written(&scopes, def)
                {
                    continue;
                }
                let shown = crate::facts::name_of(name);
                cx.report(param, format!("`{shown}` is only read through and could point to `const`")).emit();
            }
        }
    }
}

/// Whether a use of a pointer parameter only reads a scalar through it or compares it.
fn read_only(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let mut node = name;
    while let Some(parent) = node.parent().filter(|p| p.kind() == tx0_c::kind::PAREN_EXPR) {
        node = parent;
    }
    let Some(parent) = node.parent() else { return false };
    let access = match parent.kind() {
        k if k == PREFIX_EXPR && parent.first_token().is_some_and(|t| t.kind() == STAR) => parent,
        k if k == FIELD_EXPR && parent.child_token(ARROW).is_some() => parent,
        k if k == INDEX_EXPR && parent.first_child() == Some(node) => parent,
        k if k == BINARY_EXPR => {
            return crate::syntax::operation(parent).is_some_and(|o| {
                [tx0_c::kind::EQ2, tx0_c::kind::NEQ, tx0_c::kind::AMP2, tx0_c::kind::PIPE2].contains(&o.op())
            });
        }
        k if k == tx0_c::kind::IF_STMT || k == tx0_c::kind::WHILE_STMT => return true,
        k if k == tx0_c::kind::CONDITIONAL_EXPR => return parent.first_child() == Some(node),
        _ => return false,
    };
    // The value read must be a scalar, not an array or a struct that hands out an address.
    let scalar = type_of(scopes, access).is_some_and(|t| {
        t.derived.is_empty() && t.is_integer_or_pointer()
            || t.derived.is_empty() && t.base == crate::types::Base::Floating
    });
    if !scalar {
        return false;
    }
    let mut place = access;
    while let Some(up) = place.parent().filter(|p| p.kind() == tx0_c::kind::PAREN_EXPR) {
        place = up;
    }
    let Some(user) = place.parent() else { return false };
    match user.kind() {
        k if k == ASSIGN_EXPR => user.first_child() != Some(place),
        k if k == POSTFIX_EXPR => false,
        k if k == PREFIX_EXPR => user
            .first_token()
            .is_some_and(|t| [tx0_c::kind::BANG, tx0_c::kind::MINUS, tx0_c::kind::TILDE].contains(&t.kind())),
        k if k == tx0_c::kind::INDEX_EXPR => user.first_child() != Some(place),
        _ => [
            BINARY_EXPR,
            tx0_c::kind::ARG_LIST,
            tx0_c::kind::INIT_DECLARATOR,
            tx0_c::kind::RETURN_STMT,
            tx0_c::kind::CONDITIONAL_EXPR,
            tx0_c::kind::IF_STMT,
            tx0_c::kind::WHILE_STMT,
            tx0_c::kind::DO_STMT,
            tx0_c::kind::FOR_STMT,
            tx0_c::kind::SWITCH_STMT,
            tx0_c::kind::CAST_EXPR,
        ]
        .contains(&user.kind()),
    }
}
