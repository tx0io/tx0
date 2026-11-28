use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CONSTRUCTOR_DECL, DOC_COMMENT, FIELD_DECL, METHOD_DECL, NAME};

use super::local_types::TYPE_DECLS;

/// `@Deprecated` tells the compiler and tools to warn; the `@deprecated` tag in the
/// documentation tells readers why and what to use instead. One without the other leaves
/// either the warning or the explanation out.
///
/// Reported is a declaration with a documentation comment that has the annotation but not
/// the tag, or the tag but not the annotation.
pub(crate) struct DeprecationWithoutDocTag(RuleInfo);

impl DeprecationWithoutDocTag {
    pub(crate) fn new() -> Self {
        Self(info(
            "deprecation-without-doc-tag",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a declaration is marked deprecated by the annotation or by the documentation tag, but not by both",
        ))
    }
}

impl Default for DeprecationWithoutDocTag {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeprecationWithoutDocTag {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in TYPE_DECLS.iter().copied().chain([METHOD_DECL, CONSTRUCTOR_DECL, FIELD_DECL]) {
            for node in cx.nodes_of(kind) {
                let Some(first) = node.first_token() else { continue };
                let Some(doc) = first.leading_trivia().filter(|p| p.kind() == DOC_COMMENT).last() else {
                    continue;
                };
                let tag = doc.text().windows(11).any(|w| w == b"@deprecated");
                let annotation = crate::decl::annotated(node, "Deprecated");
                if tag != annotation {
                    let message = if tag {
                        "the documentation says deprecated but the annotation is missing"
                    } else {
                        "the annotation says deprecated but the documentation does not say why"
                    };
                    found.push((node.child(NAME).unwrap_or(node), message));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
