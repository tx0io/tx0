use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ABSTRACT_KW, BASE_LIST, BASE_TYPE, CLASS_DECL, IDENT, METHOD_DECL, NAME, NAMED_TYPE, OVERRIDE_KW, PARAM,
    PARAM_LIST,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{
    has_base_class, has_modifier, has_word_modifier, in_test_code, members, name, name_text, text_has,
};

/// `IEquatable<T>.Equals` is only half of equality. `Dictionary<TKey, TValue>`, `HashSet<T>`
/// and LINQ's `Distinct` take the hash code from `GetHashCode`, so a type that implements
/// `IEquatable<T>` and keeps the inherited, identity-based `GetHashCode` gives equal values
/// different hash codes, and the collections miss keys that are there. `object.Equals`,
/// non-generic collections and `==` on `object` use `Equals(object)`, which then disagrees
/// with `Equals(T)`. A type that implements `IEquatable<T>` overrides both.
///
/// Reported are classes, not partial, not abstract, outside tests and without a base class other than interfaces, that name `IEquatable<...>` in their base
/// list, declare a public `Equals` with one parameter, and override neither `GetHashCode`
/// nor `Equals(object)`, or only one of them. Records get both from the compiler, and the
/// inherited members of structs compare and hash the fields, so both are left alone.
pub(crate) struct EquatableWithoutObjectEquality(RuleInfo);

impl EquatableWithoutObjectEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "equatable-without-object-equality",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a type implements typed equality but keeps the inherited object equality or hash code, so the two disagree",
        ))
    }
}

impl Default for EquatableWithoutObjectEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EquatableWithoutObjectEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !text_has(cx, &["IEquatable"]) {
            return;
        }
        for ty in cx.nodes_of(CLASS_DECL) {
            if has_word_modifier(ty, "partial")
                || has_modifier(ty, ABSTRACT_KW)
                || !equatable(ty)
                || has_base_class(ty)
                || in_test_code(cx, ty)
            {
                continue;
            }
            let method = |wanted: &[u8], params: usize, overriding: bool| {
                members(ty).find(|m| {
                    m.kind() == METHOD_DECL
                        && name(*m) == Some(wanted)
                        && has_modifier(*m, OVERRIDE_KW) == overriding
                        && m.child(PARAM_LIST)
                            .map_or(0, |l| l.children().filter(|p| p.kind() == PARAM).count())
                            == params
                })
            };
            let Some(typed) = method(b"Equals", 1, false) else { continue };
            let missing =
                match (method(b"Equals", 1, true).is_some(), method(b"GetHashCode", 0, true).is_some()) {
                    (true, true) => continue,
                    (false, false) => "`Equals(object)` nor `GetHashCode`",
                    (true, false) => "`GetHashCode`",
                    (false, true) => "`Equals(object)`",
                };
            let verb = if missing.contains("nor") { "overrides neither" } else { "does not override" };
            let type_name = name_text(ty);
            cx.report(
                ty.child(NAME).unwrap_or(ty),
                format!("`{type_name}` implements `IEquatable` but {verb} {missing}"),
            )
            .label(typed.child(NAME).unwrap_or(typed), "typed equality defined here")
            .note("override `Equals(object)` to call the typed `Equals`, and `GetHashCode` to agree with it")
            .emit();
        }
    }
}

/// Whether a type names `IEquatable<...>` in its base list.
fn equatable(ty: SyntaxNode<'_>) -> bool {
    ty.child(BASE_LIST).into_iter().flat_map(SyntaxNode::children).filter(|b| b.kind() == BASE_TYPE).any(
        |b| {
            b.descendants().filter(|n| n.kind() == NAMED_TYPE).take(1).any(|t| {
                t.child_tokens()
                    .filter(|t| t.kind() == IDENT)
                    .last()
                    .is_some_and(|t| t.text() == b"IEquatable")
            })
        },
    )
}
