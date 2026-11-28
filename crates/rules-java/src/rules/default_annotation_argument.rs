use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{
    ANNOTATION, ANNOTATION_ARGS, ANNOTATION_TYPE_DECL, DEFAULT_VALUE, ELEMENT_VALUE_PAIR, METHOD_DECL,
};
use tx0_syntax::SyntaxNode;

use crate::decl;
use crate::syntax::same_tokens;

/// `@Column(nullable = true)` or `@Autowired(required = true)` repeat what the annotation
/// says without arguments; the reader has to know the default to see that nothing is set.
///
/// Reported is an element set to its default value, for annotation types declared in this
/// file and for a few well-known ones: `required = true` of `Autowired` and
/// `RequestParam`, `readOnly = false` of `Transactional`, and `nullable = true`,
/// `unique = false`, `insertable = true` and `updatable = true` of `Column`. The fix
/// removes the element.
pub(crate) struct DefaultAnnotationArgument(RuleInfo);

impl DefaultAnnotationArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "default-annotation-argument",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an annotation is given a value that is the default of that element anyway",
        ))
    }
}

impl Default for DefaultAnnotationArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultAnnotationArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for annotation in cx.nodes_of(ANNOTATION) {
            let Some(name) = super::facts::annotation_simple_name(annotation) else { continue };
            let Some(args) = annotation.child(ANNOTATION_ARGS) else { continue };
            let local = super::local_types::declared(cx, name).filter(|d| d.kind() == ANNOTATION_TYPE_DECL);
            for pair in args.children().filter(|c| c.kind() == ELEMENT_VALUE_PAIR) {
                let (Some(element), Some(value)) = (pair.first_token(), pair.children().last()) else {
                    continue;
                };
                let default = match local {
                    Some(decl_node) => {
                        local_default(decl_node, element.text()).is_some_and(|d| same_tokens(d, value))
                    }
                    None => known_default(name, element.text(), value.text()),
                };
                if default {
                    found.push((pair, args));
                }
            }
        }
        for (pair, args) in found {
            let only = args.children().count() == 1;
            let report = cx.report(pair, "this value is the default of the element");
            if only {
                report
                    .fix(
                        tx0_diagnostics::Applicability::Safe,
                        "remove the arguments",
                        vec![tx0_rule::replace(args, "")],
                    )
                    .emit();
            } else {
                report.emit();
            }
        }
    }
}

/// The default value of an element of an annotation type of the file.
fn local_default<'a>(decl_node: SyntaxNode<'a>, element: &[u8]) -> Option<SyntaxNode<'a>> {
    decl::members(decl_node)
        .find(|m| m.kind() == METHOD_DECL && decl::name(*m) == Some(element))?
        .child(DEFAULT_VALUE)?
        .children()
        .last()
}

/// Whether a value is the default of an element of a well-known annotation.
fn known_default(annotation: &[u8], element: &[u8], value: &[u8]) -> bool {
    matches!(
        (annotation, element, value),
        (b"Autowired" | b"RequestParam", b"required", b"true")
            | (b"Transactional", b"readOnly", b"false")
            | (b"Column", b"nullable" | b"insertable" | b"updatable", b"true")
            | (b"Column", b"unique", b"false")
    )
}
