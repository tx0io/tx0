use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ACCESSOR, ACCESSOR_LIST, CLASS_DECL, CONST_KW, FIELD_DECL, IDENT, MEMBER_ACCESS, METHOD_DECL, NAME_REF,
    OVERRIDE_KW, PARAM, PARAM_LIST, PROPERTY_DECL, READONLY_KW, STATIC_KW, THIS_EXPR, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{has_modifier, members, name, name_text, text_has};

/// A dictionary or a hash set files an object under the hash code it has when it is added.
/// If `GetHashCode` reads a field that changes afterwards, the object sits under its old
/// hash: lookups miss it, `Remove` fails and the set can hold it twice. Hash codes should
/// come from fields that do not change once the object is built, `readonly` fields and
/// properties without a setter or with `init` only.
///
/// Reported is the first read, in a `GetHashCode` override of a class that also overrides
/// `Equals`, of an instance field that is not `readonly` or of an auto-property of the class
/// with a `set` accessor.
pub(crate) struct HashCodeOfMutableField(RuleInfo);

impl HashCodeOfMutableField {
    pub(crate) fn new() -> Self {
        Self(info(
            "hash-code-of-mutable-field",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a hash code is computed from a field that can change while the object is in a hash table",
        ))
    }
}

impl Default for HashCodeOfMutableField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HashCodeOfMutableField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !text_has(cx, &["GetHashCode"]) {
            return;
        }
        for ty in cx.nodes_of(CLASS_DECL) {
            let overriding = |wanted: &[u8], params: usize| {
                members(ty).find(|m| {
                    m.kind() == METHOD_DECL
                        && has_modifier(*m, OVERRIDE_KW)
                        && name(*m) == Some(wanted)
                        && m.child(PARAM_LIST)
                            .map_or(0, |l| l.children().filter(|p| p.kind() == PARAM).count())
                            == params
                })
            };
            let (Some(hash), Some(_)) = (overriding(b"GetHashCode", 0), overriding(b"Equals", 1)) else {
                continue;
            };
            let mutable = mutable_members(ty);
            if mutable.is_empty() {
                continue;
            }
            let read = hash.descendants().find_map(|n| {
                let ident = if n.kind() == NAME_REF && n.children().next().is_none() {
                    n.child_token(IDENT)?
                } else if n.kind() == MEMBER_ACCESS && n.first_child().is_some_and(|c| c.kind() == THIS_EXPR)
                {
                    n.child_tokens().filter(|t| t.kind() == IDENT).last()?
                } else {
                    return None;
                };
                let text = String::from_utf8_lossy(ident.text()).into_owned();
                mutable.contains(&text).then_some((n, text))
            });
            if let Some((node, field)) = read {
                cx.report(
                    node,
                    format!("`GetHashCode` reads `{field}`, which can change after the object is hashed"),
                )
                .note("compute the hash code from members that do not change once the object is built")
                .emit();
            }
        }
    }
}

/// The names of the instance fields that are not `readonly` and the auto-properties with a
/// `set` accessor of a class.
fn mutable_members(ty: SyntaxNode<'_>) -> Vec<String> {
    let mut out = Vec::new();
    for member in members(ty) {
        if has_modifier(member, STATIC_KW) {
            continue;
        }
        if member.kind() == FIELD_DECL
            && !has_modifier(member, READONLY_KW)
            && !has_modifier(member, CONST_KW)
        {
            out.extend(member.children().filter(|d| d.kind() == VAR_DECLARATOR).map(name_text));
        }
        if member.kind() == PROPERTY_DECL {
            let accessors: Vec<SyntaxNode<'_>> = member
                .child(ACCESSOR_LIST)
                .into_iter()
                .flat_map(SyntaxNode::children)
                .filter(|a| a.kind() == ACCESSOR)
                .collect();
            let automatic = !accessors.is_empty()
                && accessors.iter().all(|a| a.children().all(|c| c.kind() == tx0_csharp::kind::MODIFIERS));
            let settable =
                accessors.iter().any(|a| a.child_tokens().any(|t| t.kind() == IDENT && t.text() == b"set"));
            if automatic && settable {
                out.push(name_text(member));
            }
        }
    }
    out
}
