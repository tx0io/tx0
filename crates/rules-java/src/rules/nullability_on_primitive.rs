use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{FIELD_DECL, METHOD_DECL, PARAM, PRIMITIVE_TYPE, VOID_KW};

use super::facts::annotations_named;

/// `@Nullable int` promises a null that an `int` cannot hold, and `@NonNull int` states the
/// obvious. Either the type was meant to be a box, or the annotation is noise.
///
/// Reported is an annotation named `Nullable`, `CheckForNull`, `NonNull`, `Nonnull` or
/// `NotNull` on a method, parameter or field whose type is primitive.
pub(crate) struct NullabilityOnPrimitive(RuleInfo);

impl NullabilityOnPrimitive {
    pub(crate) fn new() -> Self {
        Self(info(
            "nullability-on-primitive",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a nullness annotation is put on a primitive type, which can never be null",
        ))
    }
}

impl Default for NullabilityOnPrimitive {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullabilityOnPrimitive {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names = ["Nullable", "CheckForNull", "NonNull", "Nonnull", "NotNull"];
        let mut found = Vec::new();
        for kind in [METHOD_DECL, PARAM, FIELD_DECL] {
            for node in cx.nodes_of(kind) {
                let primitive = node.child(PRIMITIVE_TYPE).is_some_and(|t| t.child_token(VOID_KW).is_none())
                    && !node.children().any(|c| c.kind() == tx0_java::kind::DIMS)
                    && !node
                        .children()
                        .filter(|c| c.kind() == tx0_java::kind::DECLARATOR)
                        .any(|d| d.child(tx0_java::kind::DIMS).is_some());
                if !primitive {
                    continue;
                }
                found.extend(annotations_named(node, &names));
            }
        }
        found.sort_by_key(|n| n.id());
        for annotation in found {
            cx.report(annotation, "a primitive value is never null").emit();
        }
    }
}
