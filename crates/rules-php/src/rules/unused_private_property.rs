use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::unused_private_member::Mentions;
use crate::syntax::has_modifier;

/// A private property that nothing in its class reads or writes after declaring it: it
/// is dead state, or the code that should use it uses something else. Properties with
/// attributes or annotations, which frameworks read by reflection, and classes that use
/// traits, `__get` or `__set`, or convert themselves to arrays, are left alone.
pub(crate) struct UnusedPrivateProperty(RuleInfo);

impl UnusedPrivateProperty {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-private-property",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a private property is never used in its class",
        ))
    }
}

/// Whether a declaration carries attributes or a doc comment with annotations.
fn annotated(decl: SyntaxNode<'_>) -> bool {
    decl.child(ATTRIBUTE_LIST).is_some()
        || decl.first_token().is_some_and(|t| {
            t.leading_trivia().any(|p| {
                p.kind() == DOC_COMMENT
                    && p.text().windows(2).any(|w| w[0] == b'@' && w[1].is_ascii_uppercase())
            })
        })
}

impl Rule for UnusedPrivateProperty {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let classes: Vec<_> =
            [CLASS_DECL, ENUM_DECL, ANON_CLASS].into_iter().flat_map(|k| cx.nodes_of(k)).collect();
        for class in classes {
            let Some(body) = class.child(CLASS_BODY) else { continue };
            let text = String::from_utf8_lossy(class.text());
            if [
                "get_object_vars",
                "(array) $this",
                "(array)$this",
                "$this as ",
                "serialize",
                "__sleep",
                "Reflection",
                "var_export",
            ]
            .iter()
            .any(|w| text.contains(w))
            {
                continue;
            }
            // A trait the class uses can reach its private members.
            if body.children().any(|m| m.kind() == TRAIT_USE) {
                continue;
            }
            let mentions = Mentions::of(class);
            if mentions.magic {
                continue;
            }
            let mut declared: Vec<SyntaxNode<'_>> = Vec::new();
            for member in body.children() {
                match member.kind() {
                    PROPERTY_DECL if has_modifier(member, PRIVATE_KW) && !annotated(member) => {
                        declared.extend(
                            member
                                .children()
                                .filter(|c| c.kind() == PROPERTY_ITEM)
                                .filter_map(|i| i.child(VARIABLE)),
                        );
                    }
                    METHOD_DECL => {
                        // Promoted constructor parameters.
                        for param in
                            member.child(PARAM_LIST).into_iter().flat_map(tx0_syntax::SyntaxNode::children)
                        {
                            if has_modifier(param, PRIVATE_KW) && !annotated(param) {
                                declared.extend(param.child(VARIABLE));
                            }
                        }
                    }
                    _ => {}
                }
            }
            for var in declared {
                let name = String::from_utf8_lossy(var.text().get(1..).unwrap_or_default()).into_owned();
                if mentions.property(&name) {
                    continue;
                }
                cx.report(var, format!("the private property `${name}` is never used"))
                    .note("nothing outside the class can use it; remove it or use it")
                    .emit();
            }
        }
    }
}
