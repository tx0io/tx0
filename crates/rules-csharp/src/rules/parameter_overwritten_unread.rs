use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    BLOCK, CONSTRUCTOR_DECL, EXPR_STMT, LOCAL_FUNCTION, METHOD_DECL, NAME, PARAM, PARAM_LIST,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{is_local, is_null, mentions, operation, unparen};

use super::info;

/// When a method begins by assigning a by-value parameter without reading it, the argument
/// the caller passed is thrown away. Either the parameter is not needed, or the assignment
/// was meant for another variable. The rule reports such an assignment when it is the first
/// statement of a method, constructor or local function and its value does not mention the
/// parameter. Setting it to `null` is left alone: that is meant to drop a reference, even
/// where it has no effect.
pub(crate) struct ParameterOverwrittenUnread(RuleInfo);

impl ParameterOverwrittenUnread {
    pub(crate) fn new() -> Self {
        Self(info(
            "parameter-overwritten-unread",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a parameter is assigned in the first statement of its method, before its value is ever read",
        ))
    }
}

impl Default for ParameterOverwrittenUnread {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParameterOverwrittenUnread {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [METHOD_DECL, CONSTRUCTOR_DECL, LOCAL_FUNCTION] {
            for decl in cx.nodes_of(kind) {
                let Some(first) = decl.child(BLOCK).and_then(|b| b.children().next()) else { continue };
                if first.kind() != EXPR_STMT {
                    continue;
                }
                let Some(op) = first.first_child().map(unparen).and_then(operation) else { continue };
                if op.operator != "=" {
                    continue;
                }
                let name = op.left.text();
                let is_param = decl
                    .child(PARAM_LIST)
                    .into_iter()
                    .flat_map(tx0_syntax::SyntaxNode::children)
                    .filter(|p| p.kind() == PARAM)
                    .any(|p| p.child(NAME).is_some_and(|n| n.text() == name));
                if !is_param || is_null(op.right) || mentions(op.right, name) || !is_local(op.left) {
                    continue;
                }
                let shown = String::from_utf8_lossy(name).into_owned();
                cx.report(first, format!("the parameter `{shown}` is overwritten before its value is read"))
                    .emit();
            }
        }
    }
}
