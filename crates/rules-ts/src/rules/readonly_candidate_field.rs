use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{
    ASSIGN_EXPR, CLASS_BODY, CONSTRUCTOR, POSTFIX_EXPR, PREFIX_EXPR, PRIVATE_KW, PRIVATE_NAME, PROPERTY_DECL,
    READONLY_KW, THIS_EXPR,
};

use super::info;
use crate::syntax::{operation, unparen};

/// A field that never changes after construction can say so with `readonly`; the
/// compiler then stops later code from changing it by accident and readers know it is
/// fixed.
///
/// Reported are private fields, by modifier or `#` name, that are not `readonly` and are
/// assigned only in their initializer or the constructor, in TypeScript.
pub(crate) struct ReadonlyCandidateField(RuleInfo);

impl ReadonlyCandidateField {
    pub(crate) fn new() -> Self {
        Self(info(
            "readonly-candidate-field",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a private field is assigned only where it is declared or in the constructor, but is not `readonly`",
        ))
    }
}

impl Default for ReadonlyCandidateField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReadonlyCandidateField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let path = cx.path();
        if [".js", ".jsx", ".mjs", ".cjs"].iter().any(|e| path.ends_with(e)) {
            return;
        }
        for body in cx.nodes_of(CLASS_BODY) {
            let fields: Vec<_> = body
                .children()
                .filter(|f| f.kind() == PROPERTY_DECL)
                .filter(|f| {
                    (f.child_token(PRIVATE_KW).is_some() || f.child_token(PRIVATE_NAME).is_some())
                        && f.child_token(READONLY_KW).is_none()
                        && f.child_token(tx0_ts::kind::STATIC_KW).is_none()
                        && f.child_token(tx0_ts::kind::DECLARE_KW).is_none()
                })
                .collect();
            if fields.is_empty() {
                continue;
            }
            let mut written: Vec<Vec<u8>> = Vec::new();
            for node in body.descendants() {
                let target = if node.kind() == ASSIGN_EXPR {
                    operation(node).map(|o| o.left)
                } else if node.kind() == PREFIX_EXPR || node.kind() == POSTFIX_EXPR {
                    node.first_child()
                } else {
                    None
                };
                let Some(target) = target.map(unparen) else { continue };
                if target.kind() != tx0_ts::kind::MEMBER_EXPR {
                    continue;
                }
                let (Some(object), Some(last)) = (target.first_child(), target.last_token()) else {
                    continue;
                };
                let name = crate::syntax::token_str(last);
                if unparen(object).kind() != THIS_EXPR {
                    continue;
                }
                let in_constructor = node
                    .ancestors()
                    .find(|a| crate::syntax::FUNCTIONS.contains(&a.kind()))
                    .is_some_and(|f| f.kind() == CONSTRUCTOR);
                if !in_constructor {
                    written.push(name.as_bytes().to_vec());
                }
            }
            let destructured = body
                .descendants()
                .any(|n| n.kind() == tx0_ts::kind::ARRAY_EXPR || n.kind() == tx0_ts::kind::OBJECT_EXPR)
                && body.descendants().any(|n| {
                    n.kind() == ASSIGN_EXPR
                        && operation(n).is_some_and(|o| {
                            unparen(o.left).kind() != tx0_ts::kind::MEMBER_EXPR
                                && unparen(o.left).kind() != tx0_ts::kind::NAME_REF
                        })
                });
            if destructured {
                continue;
            }
            for field in fields {
                let Some(name) = crate::syntax::member_name_token(field) else { continue };
                if !written.iter().any(|w| w.as_slice() == name.text()) {
                    cx.report_span(
                        crate::syntax::token_span(name),
                        crate::symbol(field),
                        format!(
                            "`{}` is never changed after construction and could be `readonly`",
                            crate::syntax::token_str(name)
                        ),
                    )
                    .emit();
                }
            }
        }
    }
}
