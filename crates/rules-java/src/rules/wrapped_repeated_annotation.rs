use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ANNOTATION, ANNOTATION_ARGS, ELEMENT_VALUE_ARRAY};

/// Since Java 8, an annotation marked repeatable can be written several times, as
/// `@Header("a") @Header("b")`. Writing `@Headers({@Header("a"), @Header("b")})` names the
/// container that the compiler would add itself.
///
/// Reported is an annotation whose only value is an array of at least one annotation, each
/// named like the container without its trailing `s`.
pub(crate) struct WrappedRepeatedAnnotation(RuleInfo);

impl WrappedRepeatedAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "wrapped-repeated-annotation",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "repeated annotations are wrapped in their container by hand, where they can be written one after another",
        ))
    }
}

impl Default for WrappedRepeatedAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WrappedRepeatedAnnotation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for annotation in cx.nodes_of(ANNOTATION) {
            let Some(container) = super::facts::annotation_simple_name(annotation) else { continue };
            let Some(singular) = container.strip_suffix(b"s") else { continue };
            let Some(args) = annotation.child(ANNOTATION_ARGS) else { continue };
            let mut values = args.children();
            let (Some(array), None) = (values.next(), values.next()) else { continue };
            if array.kind() != ELEMENT_VALUE_ARRAY {
                continue;
            }
            let items: Vec<_> = array.children().collect();
            let repeated = !items.is_empty()
                && items.iter().all(|i| {
                    i.kind() == ANNOTATION && super::facts::annotation_simple_name(*i) == Some(singular)
                });
            if repeated {
                found.push(annotation);
            }
        }
        for annotation in found {
            cx.report(annotation, "these annotations can be repeated without their container").emit();
        }
    }
}
