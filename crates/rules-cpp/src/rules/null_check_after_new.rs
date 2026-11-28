use tx0_cpp::kind::{ARG_LIST, EQ, IF_STMT, INIT_DECLARATOR, NEW_EXPR, TYPE_NAME};

use crate::facts::name_of;
use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Plain `new` reports a failed allocation with `std::bad_alloc` and never returns null, so the
/// check after it is dead code that suggests a handling that does not happen. `new
/// (std::nothrow)` returns null instead, if that is what the code expects.
pub(crate) struct NullCheckAfterNew(RuleInfo);

impl NullCheckAfterNew {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-check-after-new",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "the result of `new` is compared with null, which never holds since `new` throws on failure",
        ))
    }
}

impl Default for NullCheckAfterNew {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullCheckAfterNew {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("new") {
            return;
        }
        let scopes = Scopes::of(cx);
        for statement in cx.nodes_of(IF_STMT) {
            let Some(condition) = statement.children().next() else { continue };
            let Some(decl) = super::null_tested(&scopes, condition, true) else { continue };
            if decl.node.kind() != INIT_DECLARATOR || decl.node.child_token(EQ).is_none() {
                continue;
            }
            let Some(new) = decl.node.children().last().map(unparen).filter(|v| v.kind() == NEW_EXPR) else {
                continue;
            };
            let placement = match (new.child(ARG_LIST), new.child(TYPE_NAME)) {
                (Some(args), Some(ty)) => args.text_range().start < ty.text_range().start,
                _ => false,
            };
            // The check must follow the declaration directly.
            let follows =
                decl.node.parent().and_then(tx0_syntax::SyntaxNode::next_sibling) == Some(statement);
            if placement || !follows {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(condition, format!("`{name}` comes from `new`, which never returns null"))
                .note("remove the check, or allocate with `new (std::nothrow)` if null is to be handled")
                .emit();
        }
    }
}
