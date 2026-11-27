use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_TYPE, FIELD_DECL, METHOD_DECL, PUBLIC_KW};
use tx0_syntax::SyntaxNode;

use crate::decl;

/// `public ArrayList<String> names()` ties every caller to `ArrayList`; changing it to
/// another list later breaks them. `List<String>` promises what callers need.
///
/// Reported is a parameter or return type of a public method, or the type of a public
/// field, that is `ArrayList`, `LinkedList`, `HashMap`, `TreeMap`, `LinkedHashMap`,
/// `HashSet`, `TreeSet` or `LinkedHashSet`.
pub(crate) struct ImplementationTypeInSignature(RuleInfo);

impl ImplementationTypeInSignature {
    pub(crate) fn new() -> Self {
        Self(info(
            "implementation-type-in-signature",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a public method or field is declared with a concrete collection class such as `ArrayList` where the interface would do",
        ))
    }
}

impl Default for ImplementationTypeInSignature {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImplementationTypeInSignature {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let concrete = |t: SyntaxNode<'_>| {
            t.kind() == CLASS_TYPE
                && matches!(
                    decl::simple_name(t),
                    Some(
                        b"ArrayList"
                            | b"LinkedList"
                            | b"HashMap"
                            | b"TreeMap"
                            | b"LinkedHashMap"
                            | b"HashSet"
                            | b"TreeSet"
                            | b"LinkedHashSet"
                    )
                )
        };
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if !decl::has_modifier(method, PUBLIC_KW) || decl::annotated(method, "Override") {
                continue;
            }
            if let Some(ty) = decl::return_type(method).filter(|t| concrete(*t)) {
                found.push(ty);
            }
            for param in decl::parameters(method) {
                if let Some(ty) = crate::scope::type_child(param).filter(|t| concrete(*t)) {
                    found.push(ty);
                }
            }
        }
        for field in cx.nodes_of(FIELD_DECL) {
            if decl::has_modifier(field, PUBLIC_KW)
                && let Some(ty) = crate::scope::type_child(field).filter(|t| concrete(*t))
            {
                found.push(ty);
            }
        }
        found.sort_by_key(|n| n.id());
        for ty in found {
            cx.report(ty, "this concrete collection class is part of the public signature").emit();
        }
    }
}
