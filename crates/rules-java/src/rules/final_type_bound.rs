use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, CLASS_TYPE, EXTENDS_KW, FINAL_KW, TYPE_PARAM, WILDCARD};

use crate::decl;

/// `<T extends String>` and `List<? extends Integer>` allow no type but `String` and
/// `Integer`, which are final. The type variable or wildcard adds nothing; the class
/// itself says the same.
///
/// Reported is an `extends` bound that is `String`, a box of a primitive, or a final class
/// declared in this file.
pub(crate) struct FinalTypeBound(RuleInfo);

impl FinalTypeBound {
    pub(crate) fn new() -> Self {
        Self(info(
            "final-type-bound",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a type parameter or wildcard is bounded by a final class, so the only type it can stand for is that class",
        ))
    }
}

impl Default for FinalTypeBound {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FinalTypeBound {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [TYPE_PARAM, WILDCARD] {
            for node in cx.nodes_of(kind) {
                if node.child_token(EXTENDS_KW).is_none() && kind == WILDCARD {
                    continue;
                }
                if node
                    .ancestors()
                    .find(|a| a.kind() == tx0_java::kind::METHOD_DECL)
                    .is_some_and(|m| decl::annotated(m, "Override"))
                {
                    continue;
                }
                let bounds: Vec<_> = node.children().filter(|c| c.kind() == CLASS_TYPE).collect();
                let [bound] = bounds.as_slice() else { continue };
                let Some(name) = decl::simple_name(*bound) else { continue };
                if bound.child_tokens().filter(|t| tx0_java::kind::NAME_TOKENS.contains(t.kind())).count()
                    != 1
                {
                    continue;
                }
                let jdk_final = matches!(
                    name,
                    b"String"
                        | b"Integer"
                        | b"Long"
                        | b"Short"
                        | b"Byte"
                        | b"Character"
                        | b"Boolean"
                        | b"Double"
                        | b"Float"
                ) && !cx.tree().text().is_empty()
                    && super::local_types::declared(cx, name).is_none();
                let local_final = super::local_types::declared(cx, name)
                    .is_some_and(|d| d.kind() == CLASS_DECL && decl::has_modifier(d, FINAL_KW));
                if jdk_final || local_final {
                    found.push(*bound);
                }
            }
        }
        found.sort_by_key(|n| n.id());
        for bound in found {
            cx.report(bound, "this bound is a final class, so nothing else can stand here").emit();
        }
    }
}
