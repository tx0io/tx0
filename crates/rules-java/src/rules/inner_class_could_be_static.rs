use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{
    CLASS_DECL, DECLARATOR, FIELD_DECL, METHOD_CALL, METHOD_DECL, NAME, NAME_REF, STATIC_KW, THIS_EXPR,
};
use tx0_syntax::SyntaxNode;

use crate::decl;
use crate::scope::{Scopes, Target};
use crate::syntax::Call;

/// A class declared inside another without `static` holds a hidden reference to an
/// enclosing instance. When it never uses that instance, the reference only keeps the
/// enclosing object alive longer, and serializes it along.
///
/// Reported is a member class without `static` in a class that names no supertype, whose
/// body uses no `this` of the enclosing class, no field or method of it that is not
/// static, and no name the file does not resolve.
pub(crate) struct InnerClassCouldBeStatic(RuleInfo);

impl InnerClassCouldBeStatic {
    pub(crate) fn new() -> Self {
        Self(info(
            "inner-class-could-be-static",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "an inner class never uses the instance of its enclosing class, yet every instance of it keeps a reference to one",
        ))
    }
}

impl Default for InnerClassCouldBeStatic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InnerClassCouldBeStatic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for inner in cx.nodes_of(CLASS_DECL) {
            if decl::has_modifier(inner, STATIC_KW) || decl::supertypes(inner).next().is_some() {
                continue;
            }
            let Some(outer) = decl::owner_type(inner).filter(|o| o.kind() == CLASS_DECL) else { continue };
            if !super::local_types::stands_alone(outer)
                || decl::owner_type(outer).is_some() && !decl::has_modifier(outer, STATIC_KW)
            {
                continue;
            }
            if uses_outer(&scopes, inner, outer) {
                continue;
            }
            found.push(inner);
        }
        for inner in found {
            cx.report(
                inner.child(NAME).unwrap_or(inner),
                "this inner class never uses its enclosing instance",
            )
            .emit();
        }
    }
}

/// Whether code in `inner` may use the instance of `outer`.
fn uses_outer(scopes: &Scopes<'_>, inner: SyntaxNode<'_>, outer: SyntaxNode<'_>) -> bool {
    let outer_methods: Vec<(&[u8], bool)> = decl::members(outer)
        .filter(|m| m.kind() == METHOD_DECL)
        .filter_map(|m| decl::name(m).map(|n| (n, decl::has_modifier(m, STATIC_KW))))
        .collect();
    let inner_methods: Vec<&[u8]> =
        inner.descendants().filter(|d| d.kind() == METHOD_DECL).filter_map(decl::name).collect();
    for node in inner.descendants() {
        let kind = node.kind();
        if kind == THIS_EXPR && node.first_child().is_some() {
            return true;
        }
        if kind == NAME_REF {
            let parent = node.parent();
            let callee = parent.and_then(Call::of).is_some_and(|c| c.receiver == Some(node));
            match scopes.resolve(node) {
                Target::Variable(var) => {
                    if var.kind == crate::scope::VarKind::Field
                        && var.owner == Some(outer)
                        && !var.has_modifier(STATIC_KW)
                    {
                        return true;
                    }
                }
                Target::Unknown => {
                    let text = node.text();
                    let type_like = text.first().is_some_and(u8::is_ascii_uppercase);
                    if !type_like && !callee {
                        return true;
                    }
                }
            }
        }
        if kind == METHOD_CALL {
            let Some(call) = Call::of(node) else { continue };
            if call.receiver.is_some() {
                continue;
            }
            let name = call.name.text();
            if inner_methods.contains(&name) {
                continue;
            }
            match outer_methods.iter().find(|(n, _)| *n == name) {
                Some((_, true)) => {}
                _ => return true,
            }
        }
    }
    let _ = (FIELD_DECL, DECLARATOR);
    false
}
