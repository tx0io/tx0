use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, CLASS_BODY, CLASS_DECL, METHOD, NAME, RETURN_STMT, THIS_EXPR, TYPE_ANNOTATION};

use super::info;
use crate::syntax::{own_descendants, simple_type_name, unparen};

/// A fluent method returns the object it was called on. Declared to return the class
/// by name, a call on a subclass gives the base class type, so chaining a subclass method
/// after it fails to type-check. The return type `this` follows the subclass.
///
/// Reported are methods whose return type is the name of their class and whose `return`
/// statements all return `this`.
pub(crate) struct FluentMethodNamesClass(RuleInfo);

impl FluentMethodNamesClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "fluent-method-names-class",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a method that returns `this` declares the class as its return type, which subclasses then lose",
        ))
    }
}

impl Default for FluentMethodNamesClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FluentMethodNamesClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("return this") {
            return;
        }
        for method in cx.nodes_of(METHOD) {
            let Some(class) = method
                .parent()
                .filter(|p| p.kind() == CLASS_BODY)
                .and_then(tx0_syntax::SyntaxNode::parent)
                .filter(|c| c.kind() == CLASS_DECL)
            else {
                continue;
            };
            let Some(class_name) = class.child(NAME).map(tx0_syntax::SyntaxNode::text) else { continue };
            let Some(annotation) =
                method.child(TYPE_ANNOTATION).and_then(tx0_syntax::SyntaxNode::first_child)
            else {
                continue;
            };
            if simple_type_name(annotation).map(str::as_bytes) != Some(class_name) {
                continue;
            }
            let Some(block) = method.child(BLOCK) else { continue };
            let returns: Vec<_> =
                own_descendants(block).into_iter().filter(|n| n.kind() == RETURN_STMT).collect();
            if !returns.is_empty()
                && returns.iter().all(|r| r.first_child().map(unparen).is_some_and(|v| v.kind() == THIS_EXPR))
            {
                cx.report(
                    annotation,
                    "this method returns `this`; the return type `this` keeps the subclass type",
                )
                .emit();
            }
        }
    }
}
