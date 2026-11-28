use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{
    CLASS_BODY, CLASS_KW, CONSTRUCTOR, GET_ACCESSOR, INDEX_SIGNATURE, METHOD, NAME, PROPERTY_DECL,
    SET_ACCESSOR, STATIC_BLOCK,
};

use super::{info, shape};

/// A class with very many members usually has more than one responsibility, which makes
/// it hard to understand and to change without side effects.
///
/// Fields, methods, accessors, the constructor, index signatures and static blocks count;
/// overload signatures of a method count once each, as they are written. The limit is the
/// parameter `max` (40 by default).
pub(crate) struct ClassMemberCount(RuleInfo);

impl ClassMemberCount {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "class-member-count",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a class declares more members than the configured maximum",
        );
        info.params = vec![shape::integer_param("max", 40, "the most members a class may declare")];
        Self(info)
    }
}

impl Default for ClassMemberCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassMemberCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_BODY])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = shape::limit(cx, "max");
        let members =
            [PROPERTY_DECL, METHOD, CONSTRUCTOR, GET_ACCESSOR, SET_ACCESSOR, INDEX_SIGNATURE, STATIC_BLOCK];
        for body in cx.nodes_of(CLASS_BODY) {
            let count = body.children().filter(|m| members.contains(&m.kind())).count();
            if count <= max {
                continue;
            }
            let Some(class) = body.parent() else { continue };
            let head = class
                .child(NAME)
                .and_then(tx0_syntax::SyntaxNode::first_token)
                .or_else(|| class.child_token(CLASS_KW));
            let Some(head) = head else { continue };
            let message = format!("this class declares {count} members, more than {max}");
            cx.report_span(shape::span_of(head), crate::symbol(class), message).emit();
        }
    }
}
